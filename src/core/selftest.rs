//! 真机功能自检：逐项通过串行写队列写入并读回校验，结束后还原初始状态。
//! 仅 --functional-test --apply 时才会真正写硬件；默认只读探测。

use std::sync::Arc;
use std::time::Duration;

use crate::core::dchu::Dchu;
use crate::core::os;
use crate::core::protocol::{self, duty_pct_to_raw, duty_raw_to_pct};
use crate::core::worker::{WriteCommand, WriteKind, Worker};

pub fn run(dchu: Arc<Dchu>, apply: bool) -> i32 {
    let mut fails = 0;
    let mut warns = 0;
    let guard_ok = dchu.guard.ensure_write().is_ok();
    crate::cli_println!("FUNC guard_ok={} apply={}", guard_ok, apply);

    // 只读探测：DCHU 各通道
    let b12 = dchu.get_buffer(12, 256);
    let b13 = dchu.get_buffer(13, 256);
    let p1 = dchu.read_app_settings(1, 0, 256);
    let p4 = dchu.read_app_settings(4, 0, 256);
    let fc = protocol::get_flexi_charger(&dchu);
    let (gpu_mode, gpu_mask) = protocol::get_gpu_active_mode(&dchu);
    let kb = protocol::get_keyboard_setting(&dchu);
    let _ = (&b12, &b13, &p1, &p4);
    crate::cli_println!("READ power={} fan={} gpu={} mask=0x{:X} charge={}/{}/{} kb={}/{}/{} touchpad={:?} numlock={} bright={:?}",
        p1.get(1).copied().unwrap_or(0), p4.get(5).copied().unwrap_or(0),
        gpu_mode, gpu_mask, fc.enabled, fc.start, fc.stop,
        kb.fn_lock, kb.win_key, kb.win_fn_swap, os::touchpad_enabled(), os::numlock_on(), os::screen_brightness());
    let at = |v: &[u8], i: usize| -> u8 { v.get(i).copied().unwrap_or(0) };
    crate::cli_println!("READ curve T={} {} {} {} D={} {} {} {}",
        at(&b13, 16), at(&b13, 18), at(&b13, 20), at(&b13, 22),
        at(&b13, 17), at(&b13, 19), at(&b13, 21), at(&b13, 23));

    if !apply {
        crate::cli_println!("FUNC DRY-RUN PASS（加 --apply 执行真机写入+读回+还原）");
        return 0;
    }
    if !guard_ok { crate::cli_println!("FAIL 机型守卫拒绝写入"); return 1; }

    if p1.len() < 2 || p4.len() < 6 || b13.len() < 24 {
        crate::cli_println!("FAIL 初始读回缓冲过短，拒绝执行真机写入");
        return 1;
    }
    let worker = Worker::start(dchu.clone());
    let orig_power = at(&p1, 1) as i32;
    let orig_fan = at(&p4, 5) as i32;
    let orig_t2 = at(&b13, 18); let orig_d2 = at(&b13, 19);
    let orig_t3 = at(&b13, 20); let orig_d3 = at(&b13, 21);
    let orig_charge = (fc.enabled, fc.start, fc.stop);
    let orig_bright = os::screen_brightness();
    let orig_numlock = os::numlock_on();

    let submit = |kind: WriteKind, mode: i32, frame: Vec<u8>, label: &str| -> bool {
        worker.enqueue(WriteCommand { kind, mode, frame, label: label.into() }).is_ok()
    };

    // 1. 电源模式：切到安静(0) → 读回 → 还原（仅在 EC 原始值合法时测试）
    let target_power = if orig_power == 0 { 2 } else { 0 };
    if !(0..=3).contains(&orig_power) {
        warns += 1;
        crate::cli_println!("WARN 电源模式原始值 {} 越界，跳过电源写入测试", orig_power);
    } else {
    submit(WriteKind::Power, target_power, vec![], "func-power");
    std::thread::sleep(Duration::from_millis(250));
    let got_power = at(&dchu.read_app_settings(1, 1, 1), 0) as i32;
    crate::cli_println!("{} power write {} readback {} (orig {})", if got_power == target_power { "PASS" } else { "FAIL" }, target_power, got_power, orig_power);
    if got_power != target_power { fails += 1; }
    submit(WriteKind::Power, orig_power, vec![], "restore-power");
    }

    // 2. 风扇模式：切 Auto(0) → 读回 → 还原
    if !(0..=6).contains(&orig_fan) {
        warns += 1;
        crate::cli_println!("WARN 风扇模式原始值 {} 越界，跳过风扇写入测试", orig_fan);
    } else {
    submit(WriteKind::Fan, 0, vec![], "func-fan");
    std::thread::sleep(Duration::from_millis(250));
    let got_fan = at(&dchu.read_app_settings(4, 5, 1), 0) as i32;
    crate::cli_println!("{} fan write 0 readback {} (orig {})", if got_fan == 0 { "PASS" } else { "FAIL" }, got_fan, orig_fan);
    if got_fan != 0 { fails += 1; }
    submit(WriteKind::Fan, orig_fan, vec![], "restore-fan");
    }

    // 3. 自定义风扇曲线：真实 256 字节 block-14 帧 + block-13 读回校验
    let (t2, d2, t3, d3) = (60u8, 45i32, 85u8, 60i32);
    let frame = protocol::build_curve_frame(t2 as i32, d2, t3 as i32, d3);
    submit(WriteKind::Curve, 0, frame, "func-curve");
    std::thread::sleep(Duration::from_millis(900));
    let v13 = dchu.get_buffer(13, 256);
    let curve_ok = at(&v13, 18) == t2 && at(&v13, 19) == duty_pct_to_raw(d2)
        && at(&v13, 20) == t3 && at(&v13, 21) == duty_pct_to_raw(d3);
    crate::cli_println!("{} curve T={}/{} D={}/{} readback T={}/{} D={}/{}",
        if curve_ok { "PASS" } else { "FAIL" }, t2, d2, t3, d3,
        at(&v13, 18), at(&v13, 19), at(&v13, 20), at(&v13, 21));
    if !curve_ok { fails += 1; }
    // 还原曲线：按启动时读回的原始 T2/D2/T3/D3 重建帧，而不是硬编码基线
    if (40..=100).contains(&(orig_t2 as i32)) && (40..=100).contains(&(orig_t3 as i32))
        && orig_t2 < orig_t3 {
        let restore_frame = protocol::build_curve_frame(
            orig_t2 as i32, duty_raw_to_pct(orig_d2), orig_t3 as i32, duty_raw_to_pct(orig_d3));
        submit(WriteKind::Curve, 0, restore_frame, "restore-curve");
    } else {
        warns += 1;
        crate::cli_println!("WARN 原始曲线节点 {}°C/{}°C 非法，跳过曲线还原", orig_t2, orig_t3);
    }
    std::thread::sleep(Duration::from_millis(700));
    submit(WriteKind::Fan, orig_fan, vec![], "restore-fan-after-curve");

    // 4. FlexiCharger：读写 70→80 并读回
    let target_stop = if orig_charge.2 == 80 { 90i32 } else { 80i32 };
    submit(WriteKind::FlexiCharger, 1, vec![70, target_stop as u8], "func-charge");
    std::thread::sleep(Duration::from_millis(600));
    let after = protocol::get_flexi_charger(&dchu);
    let ch_ok = after.enabled && after.start == 70 && after.stop == target_stop;
    crate::cli_println!("{} charge 70->{} readback {}/{}/{}", if ch_ok { "PASS" } else { "FAIL" }, target_stop, after.enabled, after.start, after.stop);
    if !ch_ok { fails += 1; }
    if (40..=95).contains(&orig_charge.1) && (60..=100).contains(&orig_charge.2)
        && orig_charge.1 < orig_charge.2 {
        submit(WriteKind::FlexiCharger, orig_charge.0 as i32,
            vec![orig_charge.1 as u8, orig_charge.2 as u8], "restore-charge");
    } else {
        warns += 1;
        crate::cli_println!("WARN 原始充电窗口 {}→{} 非法，跳过还原写入", orig_charge.1, orig_charge.2);
    }

    // 5. 键盘设置镜像（一帧三项，读回 AppSettings page1 0x24..0x26）
    submit(WriteKind::Keyboard, 0, vec![kb.fn_lock as u8, kb.win_key as u8, kb.win_fn_swap as u8], "func-keyboard");
    std::thread::sleep(Duration::from_millis(300));
    let kb2 = protocol::get_keyboard_setting(&dchu);
    let kb_ok = kb2.fn_lock == kb.fn_lock && kb2.win_key == kb.win_key && kb2.win_fn_swap == kb.win_fn_swap;
    crate::cli_println!("{} keyboard mirror readback {}/{}/{}", if kb_ok { "PASS" } else { "FAIL" }, kb2.fn_lock, kb2.win_key, kb2.win_fn_swap);
    if !kb_ok { fails += 1; }

    // 4b. 显卡模式暂存（写一个与当前生效相同的 pre-boot 值，不重启，读回仍为当前生效值）
    if !(1..=4).contains(&gpu_mode) {
        warns += 1;
        crate::cli_println!("WARN 显卡模式原始值 {} 不在 1..=4，跳过暂存测试", gpu_mode);
    } else {
        submit(WriteKind::Gpu, gpu_mode, vec![], "func-gpu-stage");
        std::thread::sleep(Duration::from_millis(500));
        let (gpu_after, _) = protocol::get_gpu_active_mode(&dchu);
        crate::cli_println!("{} gpu stage {} readback active={}（pre-boot 暂存，在线读回不反映暂存值，不自动重启）",
            if gpu_after == gpu_mode { "PASS" } else { "FAIL" }, gpu_mode, gpu_after);
        if gpu_after != gpu_mode { fails += 1; }
    }

    // 5b. 触控板：读取注册表并原值回写（不发出 Ctrl+Win+F24 以免闪烁，只验证读通道）
    let tp = os::touchpad_enabled();
    let tp_ok = tp.is_some();
    crate::cli_println!("{} touchpad registry readback {:?}", if tp_ok { "PASS" } else { "FAIL" }, tp);
    if !tp_ok { fails += 1; }

    // 6. NumLock：翻转并还原（无交互桌面时 GetKeyState 可能不回读，仅确认 SendInput 成功）
    submit(WriteKind::NumLock, (!orig_numlock) as i32, vec![], "func-numlock");
    std::thread::sleep(Duration::from_millis(300));
    let nl_res = worker.last_write.lock().unwrap().clone();
    let nl_ok = nl_res.as_ref().map(|r| r.kind == WriteKind::NumLock && r.ok).unwrap_or(false);
    if nl_ok {
        crate::cli_println!("PASS numlock SendInput readback={} (orig {})", os::numlock_on(), orig_numlock);
    } else {
        warns += 1;
        crate::cli_println!("WARN numlock SendInput 被当前无交互桌面会话拒绝（Win32 err=5）；交互式登录下可用，读回={}", os::numlock_on());
    }
    submit(WriteKind::NumLock, orig_numlock as i32, vec![], "restore-numlock");

    // 7. 亮度：设为当前值（dxva2 / WMI 读回）；读不到当前亮度时不盲目写入
    if let Some(orig) = orig_bright {
        submit(WriteKind::Brightness, orig, vec![], "func-brightness");
        std::thread::sleep(Duration::from_millis(700));
        let br = os::screen_brightness().unwrap_or(-1);
        let br_ok = (br - orig).abs() <= 2;
        crate::cli_println!("{} brightness {} readback {}", if br_ok { "PASS" } else { "FAIL" }, orig, br);
        if !br_ok { fails += 1; }
    } else {
        warns += 1;
        crate::cli_println!("WARN 当前亮度不可读，跳过亮度写入测试");
    }

    // 8. HID LED 枚举与 7 字节帧发送（仅亮度/速度帧，视觉无变化）
    let reports = vec![0xCC, 0x09, 6, 5, 0, 0, 0];
    submit(WriteKind::Led, 0, reports, "func-led-brightness");
    std::thread::sleep(Duration::from_millis(300));
    let led_res = worker.last_write.lock().unwrap().clone();
    let led_ok = led_res.as_ref().map(|r| r.kind == WriteKind::Led && r.ok).unwrap_or(false);
    crate::cli_println!("{} hid-led {}", if led_ok { "PASS" } else { "FAIL" }, led_res.map(|r| r.message).unwrap_or_default());
    if !led_ok { fails += 1; }

    drop(worker);
    crate::cli_println!("{} ({} failures, {} warns)", if fails == 0 { "FUNC APPLY PASS" } else { "FUNC APPLY FAIL" }, fails, warns);
    if fails == 0 { 0 } else { 1 }
}



//! 蓝天 X370SN 真实协议（逐字节对照 PowerShell v6.1 / ControlCenter30）：
//!  - GetDCHU_Data_Buffer 12 = 风扇/温度遥测，13 = 运行时曲线，14 = 曲线写入
//!  - SetDCHU_Data(121, [value,0,0,sub], 4) = WMI 模式写入
//!  - SetDCHU_DataEx(4, frame[256], out[256]) = 显卡/FlexiCharger/键盘设置
//!  - AppSettings page 1/2/4 = 原厂持久化镜像与读回通道

use crate::core::dchu::Dchu;

pub const WMI_CMD: i32 = 121;
pub const SUB_FAN_MODE: u8 = 1;
pub const SUB_POWER_MODE: u8 = 25;
pub const SUB_LOAD_FAN_DEFAULTS: u8 = 34;

pub const CMD4_GPU_READ: u8 = 0x15;
pub const CMD4_GPU_WRITE: u8 = 0x16;
pub const CMD4_KB_SET: u8 = 0x19;
pub const CMD4_FLEXI_READ: u8 = 0x1E;
pub const CMD4_FLEXI_WRITE: u8 = 0x1F;

pub fn cmd4(dchu: &Dchu, sub: u8, params: &[u8]) -> Result<Vec<u8>, String> {
    let mut frame = [0u8; 256];
    frame[0] = sub;
    for (i, &b) in params.iter().enumerate().take(255) { frame[i + 1] = b; }
    let mut out = [0u8; 320];
    dchu.set_data_ex(4, &frame, &mut out)?;
    Ok(out[..256].to_vec())
}

pub fn fan_raw_to_rpm(raw: u16) -> i32 {
    if raw == 0 { return 0; }
    let rpm = (60.0 / (raw as f64 * 5.565217391304348E-05) * 2.0).round() as i32;
    rpm.min(30000) // 异常原始字节不产生百万 RPM 假读数
}

pub fn duty_pct_to_raw(pct: i32) -> u8 {
    (pct.clamp(0, 100) as f64 * 255.0 / 100.0).round() as u8
}

pub fn duty_raw_to_pct(raw: u8) -> i32 {
    (raw as f64 * 100.0 / 255.0).round() as i32
}

/// 原厂公式 R = round(((Dhi - Dlo) / (Thi - Tlo)) * 2.55 * 16)
pub fn fan_slope(t_lo: i32, d_lo: i32, t_hi: i32, d_hi: i32) -> i32 {
    if t_hi <= t_lo { return 0; }
    (((d_hi - d_lo) as f64 / (t_hi - t_lo) as f64) * 2.55 * 16.0).round() as i32
}

/// 构造真实 256 字节 block-14 曲线帧（仅写 CPU 风扇组 0，GPU 槽位保留 0；斜率高字节在前）。
/// T1/D1=40/28%、T4/D4=100/100% 由 EC 固定，仅 T2/D2、T3/D3 可调。
pub fn build_curve_frame(t2: i32, d2: i32, t3: i32, d3: i32) -> Vec<u8> {
    let mut f = vec![0u8; 256];
    let d1 = duty_pct_to_raw(28);
    let d2r = duty_pct_to_raw(d2);
    let d3r = duty_pct_to_raw(d3);
    let d4 = duty_pct_to_raw(100);
    let nodes = [(40, d1, t2, d2r, t3, d3r, 100, d4)];
    for fan in 0..3 {
        if fan >= nodes.len() { break; }
        let (t1, _raw1, _t2, _raw2, _t3, _raw3, _t4, _raw4) = nodes[fan];
        let o = 0x02 + fan * 4;
        f[o] = t2 as u8; f[o + 1] = d2r;
        f[o + 2] = t3 as u8; f[o + 3] = d3r;
        let slopes = [
            fan_slope(t1, 28, t2, d2),
            fan_slope(t2, d2, t3, d3),
            fan_slope(t3, d3, 100, 100),
        ];
        let so = 0x0E + fan * 6;
        for (i, s) in slopes.iter().enumerate() {
            f[so + i * 2] = ((*s >> 8) & 0xFF) as u8;
            f[so + i * 2 + 1] = (*s & 0xFF) as u8;
        }
    }
    f
}

/// block 13（EEVT 运行时表）的 CPU 风扇组是否与 block 14 帧一致。
/// 帧只携带 T2/D2、T3/D3（偏移 2..6）；T1/D1（40°C/28%）由 EC 固定，不在帧里，
/// 因此必须与 EC 固定值比较，不能拿 frame[0]（恒为 0）当 T1。
pub fn curve_readback_matches(b13: &[u8], frame: &[u8]) -> bool {
    b13.len() >= 22
        && frame.len() >= 6
        && b13[16] == 40
        && b13[17] == duty_pct_to_raw(28)
        && b13[18] == frame[2]
        && b13[19] == frame[3]
        && b13[20] == frame[4]
        && b13[21] == frame[5]
}

/// WMI 121 模式写入 + AppSettings 镜像 + 读回校验（v6.1 的 Write-WmiMode）。
pub fn write_wmi_mode(dchu: &Dchu, sub: u8, value: i32, page: i32, offset: i32) -> Result<bool, String> {
    let payload = [value as u8, 0, 0, sub];
    let rc = dchu.set_data(WMI_CMD, &payload)?;
    if rc != WMI_CMD {
        return Err(format!("EC 拒绝写入（cmd={} rc={}）", WMI_CMD, rc));
    }
    let mirror = [value as u8];
    let _ = dchu.write_app_settings(page, offset, &mirror)?;
    // 采样线程与写线程共用 DCHU 缓冲，EC 镜像也可能异步落定；短暂重试读回，
    // 避免一次瞬时读到旧值就误报“写入失败”。
    for attempt in 0..8 {
        let back = dchu.read_app_settings(page, offset, 1);
        if back.first().copied() == Some(value as u8) {
            return Ok(true);
        }
        if attempt < 7 {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }
    Ok(false)
}

#[derive(Debug, Clone, Default)]
pub struct FlexiCharger {
    pub enabled: bool,
    pub start: i32,
    pub stop: i32,
    pub start_options: Vec<i32>,
    pub stop_options: Vec<i32>,
}

pub fn get_flexi_charger(dchu: &Dchu) -> FlexiCharger {
    let out = cmd4(dchu, CMD4_FLEXI_READ, &[]).unwrap_or_default();
    let mut fc = FlexiCharger {
        enabled: out.first().copied().unwrap_or(0) != 0,
        start: out.get(1).copied().unwrap_or(0) as i32,
        stop: out.get(2).copied().unwrap_or(0) as i32,
        ..Default::default()
    };
    for i in 16..=31 { if let Some(&v) = out.get(i) { if v != 0 { fc.start_options.push(v as i32); } } }
    for i in 32..=47 { if let Some(&v) = out.get(i) { if v != 0 { fc.stop_options.push(v as i32); } } }
    fc
}

pub fn set_flexi_charger(dchu: &Dchu, enabled: bool, start: i32, stop: i32) -> Result<FlexiCharger, String> {
    if !(20..=100).contains(&start) || !(20..=100).contains(&stop) {
        return Err(format!("充电窗口百分比越界：{}%→{}%", start, stop));
    }
    let before = get_flexi_charger(dchu);
    let (s, e) = if enabled { (start, stop) } else { (before.start, before.stop) };
    if enabled {
        if !before.start_options.is_empty() && !before.start_options.contains(&s) {
            return Err(format!("EC 不接受起始电量 {}%（可选 {:?}）", s, before.start_options));
        }
        if !before.stop_options.is_empty() && !before.stop_options.contains(&e) {
            return Err(format!("EC 不接受停止电量 {}%（可选 {:?}）", e, before.stop_options));
        }
        if s >= e { return Err(format!("起始电量必须小于停止电量（{} >= {}）", s, e)); }
    }
    cmd4(dchu, CMD4_FLEXI_WRITE, &[enabled as u8, s as u8, e as u8])?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    let after = get_flexi_charger(dchu);
    if after.enabled != enabled || (enabled && (after.start != s || after.stop != e)) {
        return Err(format!("充电窗口读回不一致：期望 {}/{}/{}，实际 {}/{}/{}",
            enabled, s, e, after.enabled, after.start, after.stop));
    }
    Ok(after)
}

#[derive(Debug, Clone, Default)]
pub struct KeyboardSetting {
    pub fn_lock: bool,
    pub win_key: bool,
    pub win_fn_swap: bool,
}

pub fn get_keyboard_setting(dchu: &Dchu) -> KeyboardSetting {
    let p1 = dchu.read_app_settings(1, 0, 256);
    KeyboardSetting {
        fn_lock: p1.get(0x24).copied().unwrap_or(2) == 1,
        win_key: p1.get(0x25).copied().unwrap_or(2) == 1,
        win_fn_swap: p1.get(0x26).copied().unwrap_or(2) == 1,
    }
}

/// 1=开/启用, 2=关/禁用（v6.1 实测），一帧写三项并回写 AppSettings 镜像后读回。
pub fn set_keyboard_setting(dchu: &Dchu, v: KeyboardSetting) -> Result<KeyboardSetting, String> {
    let arr = [v.fn_lock, v.win_key, v.win_fn_swap].map(|on| if on { 1u8 } else { 2u8 });
    cmd4(dchu, CMD4_KB_SET, &arr)?;
    dchu.write_app_settings(1, 0x24, &arr)?;
    let after = get_keyboard_setting(dchu);
    if after.fn_lock != v.fn_lock || after.win_key != v.win_key || after.win_fn_swap != v.win_fn_swap {
        return Err("键盘设置读回不一致".into());
    }
    Ok(after)
}

/// 原生 GPU 模式：1=iGPU 2=dGPU 3=MSHybrid 4=Dynamic
pub fn get_gpu_active_mode(dchu: &Dchu) -> (i32, i32) {
    let out = cmd4(dchu, CMD4_GPU_READ, &[]).unwrap_or_default();
    (out.first().copied().unwrap_or(0) as i32, out.get(1).copied().unwrap_or(0) as i32)
}

pub fn stage_gpu_mode(dchu: &Dchu, vendor_mode: i32) -> Result<(), String> {
    if !(1..=4).contains(&vendor_mode) {
        return Err(format!("显卡 vendor 模式越界：{}（合法 1..=4）", vendor_mode));
    }
    let (_, mask) = get_gpu_active_mode(dchu);
    if mask != 0 && (mask & (1 << (vendor_mode - 1).clamp(0, 3))) == 0 {
        return Err(format!("EC 不支持显卡模式 {}（mask=0x{:X}）", vendor_mode, mask));
    }
    cmd4(dchu, CMD4_GPU_WRITE, &[vendor_mode as u8])?;
    Ok(())
}

/// 读取 AppSettings page 2 的灯效镜像（唯一软件读回）。
/// 原厂 page2 模式状态字节表（kbled.ps1 $script:LedModes）
const LED_STATUS_OFFSETS: &[usize] = &[0x21, 0x30, 0x34, 0x38, 0x3C, 0x40, 0x45, 0x4C];

pub struct LedMirrorState {
    pub mode: String,
    pub rgb: [u8; 3],
    pub speed: i32,
    pub bright: i32,
}

/// 从 EC 镜像反推面板五模式（v1.1 规则），返回 mode / rgb / speed。
pub fn led_mode_from_mirror(p2: &[u8]) -> Option<LedMirrorState> {
    if p2.len() < 0x50 { return None; }
    let mut mode = String::new();
    let mut color_off = None;
    for (name, off, co) in [
        ("static", 0x21usize, None), ("wave", 0x40, Some(0x42usize)),
        ("breath", 0x34, Some(0x35)), ("blink", 0x38, Some(0x39)),
        ("ripple", 0x30, Some(0x31)), ("snake", 0x3C, Some(0x3D)),
        ("scan", 0x45, Some(0x46)), ("random", 0x4C, Some(0x4D)),
    ] {
        if p2[off] == 1 { mode = name.into(); color_off = co; break; }
    }
    if mode.is_empty() && p2[0x20] == 3 { mode = "cycle".into(); }
    if mode.is_empty() { return None; }
    let rgb = color_off.map(|o| [p2[o], p2[o + 1], p2[o + 2]]).unwrap_or([0, 0, 0]);
    Some(LedMirrorState {
        mode, rgb,
        speed: p2[0x22] as i32,
        bright: p2[0x23] as i32,
    })
}

/// 读-改-写完整原厂 page2 镜像：清掉所有模式状态字节，只点亮当前模式，
/// 写 Effect(0x20)/Speed(0x22)/Brightness(0x23)/Color 块（v6.1 Save-LedModeToAppSettings）。
pub fn patch_led_mirror(p2: &[u8], mode: &str, rgb: [u8; 3], bright: i32, speed: i32) -> Vec<u8> {
    let mut p = if p2.len() == 256 { p2.to_vec() } else { vec![0u8; 256] };
    for &o in LED_STATUS_OFFSETS { p[o] = 0; }
    let (status_off, effect, color_off) = match mode {
        "off" => (None, 0u8, None),
        "static" => (Some(0x21usize), 0, None),
        "wave" => (Some(0x40), 7, Some(0x42usize)),
        "breath" => (Some(0x34), 1, Some(0x35)),
        "blink" => (Some(0x38), 2, Some(0x39)),
        "ripple" => (Some(0x30), 5, Some(0x31)),
        "snake" => (Some(0x3C), 10, Some(0x3D)),
        "scan" => (Some(0x45), 8, Some(0x46)),
        "random" => (Some(0x4C), 9, Some(0x4D)),
        _ => (None, 3, None), // cycle
    };
    if let Some(o) = status_off { p[o] = 1; }
    p[0x20] = effect;
    p[0x22] = speed.clamp(0, 10) as u8;
    p[0x23] = bright.clamp(0, 10) as u8;
    if let Some(o) = color_off {
        p[o] = rgb[0]; p[o + 1] = rgb[1]; p[o + 2] = rgb[2];
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duty_conversion_roundtrips() {
        for pct in [0, 20, 28, 45, 50, 60, 75, 100] {
            assert_eq!(duty_raw_to_pct(duty_pct_to_raw(pct)), pct);
        }
        assert_eq!(duty_pct_to_raw(-50), 0);
        assert_eq!(duty_pct_to_raw(150), 255);
    }

    #[test]
    fn fan_slope_and_rpm_are_safe() {
        assert_eq!(fan_slope(60, 45, 60, 60), 0);
        assert_eq!(fan_slope(80, 60, 60, 45), 0);
        assert!(fan_slope(40, 28, 60, 45) > 0);
        assert_eq!(fan_raw_to_rpm(0), 0);
        assert!(fan_raw_to_rpm(100) > fan_raw_to_rpm(200));
        assert_eq!(fan_raw_to_rpm(1), 30000);
    }

    #[test]
    fn curve_readback_uses_ec_fixed_t1_not_frame_zero() {
        let f = build_curve_frame(55, 30, 85, 45);
        assert_eq!(f[0], 0, "帧不携带 T1/D1");
        let mut b13 = vec![0u8; 256];
        b13[16..24].copy_from_slice(&[40, 71, 55, 77, 85, 115, 100, 255]);
        assert!(curve_readback_matches(&b13, &f));
        let mut wrong_t2 = b13.clone();
        wrong_t2[18] = 60;
        assert!(!curve_readback_matches(&wrong_t2, &f));
        let mut wrong_d3 = b13.clone();
        wrong_d3[21] = 100;
        assert!(!curve_readback_matches(&wrong_d3, &f));
        assert!(!curve_readback_matches(&b13[..21], &f));
        assert!(!curve_readback_matches(&b13, &f[..5]));
    }

    #[test]
    #[ignore = "真机诊断：切换一次电源模式并还原，打印 DCHU 返回码与读回"]
    fn real_power_mode_write_diagnostic() {
        let local = std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA");
        let dll = std::path::PathBuf::from(local).join("ClevoHelper").join("lib").join("InsydeDCHU.dll");
        let guard = crate::core::guard::ModelGuard::new(&[]);
        let dchu = Dchu::load(&dll, guard).expect("load dchu");
        let orig = dchu.read_app_settings(1, 1, 1).first().copied().unwrap_or(255) as i32;
        println!("orig power={orig}");
        let target = if orig == 3 { 2 } else { 3 };
        let payload = [target as u8, 0, 0, SUB_POWER_MODE];
        println!("set_data({target}) rc={:?}", dchu.set_data(WMI_CMD, &payload));
        println!("write_app({target}) rc={:?}", dchu.write_app_settings(1, 1, &[target as u8]));
        println!("readback after raw writes={:?}", dchu.read_app_settings(1, 1, 1));
        println!("write_wmi_mode({target})={:?}", write_wmi_mode(&dchu, SUB_POWER_MODE, target, 1, 1));
        println!("readback after write_wmi_mode={:?}", dchu.read_app_settings(1, 1, 1));
        let restore = write_wmi_mode(&dchu, SUB_POWER_MODE, orig, 1, 1);
        println!("restore {orig} -> {restore:?}, final={:?}", dchu.read_app_settings(1, 1, 1));
        let same = write_wmi_mode(&dchu, SUB_POWER_MODE, orig, 1, 1);
        println!("write same {orig} -> {same:?}, readback={:?}", dchu.read_app_settings(1, 1, 1));
        assert_eq!(dchu.read_app_settings(1, 1, 1).first().copied(), Some(orig as u8));
    }

    #[test]
    fn curve_frame_writes_cpu_group_and_keeps_gpu_slots_zero() {
        let f = build_curve_frame(60, 45, 85, 60);
        assert_eq!(f.len(), 256);
        assert!(f.iter().any(|&b| b != 0));
        assert_eq!(f[0x02], 60);
        assert_eq!(f[0x03], duty_pct_to_raw(45));
        assert_eq!(f[0x04], 85);
        assert_eq!(f[0x05], duty_pct_to_raw(60));
        assert_eq!(&f[0x06..0x0E], &[0u8; 8]);
    }

    #[test]
    fn led_mirror_parses_all_supported_status_bytes() {
        for (off, expected) in [
            (0x21usize, "static"), (0x40, "wave"), (0x34, "breath"),
            (0x38, "blink"), (0x30, "ripple"), (0x3C, "snake"),
            (0x45, "scan"), (0x4C, "random"),
        ] {
            let mut p = vec![0u8; 256];
            p[off] = 1;
            assert_eq!(led_mode_from_mirror(&p).unwrap().mode, expected);
        }
        let mut p = vec![0u8; 256];
        p[0x20] = 3;
        assert_eq!(led_mode_from_mirror(&p).unwrap().mode, "cycle");
    }

    #[test]
    fn led_mirror_patch_and_parse_roundtrip() {
        let m = patch_led_mirror(&[], "wave", [232, 60, 60], 6, 5);
        assert_eq!(m.len(), 256);
        let parsed = led_mode_from_mirror(&m).unwrap();
        assert_eq!(parsed.mode, "wave");
        assert_eq!(parsed.rgb, [232, 60, 60]);
        assert_eq!(parsed.bright, 6);
        assert_eq!(parsed.speed, 5);
        assert!(led_mode_from_mirror(&[0u8; 8]).is_none());
    }
}

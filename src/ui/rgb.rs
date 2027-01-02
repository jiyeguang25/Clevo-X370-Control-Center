//! 灯效与外设：真 HSV 取色盘、色板、方向/亮度/速度、预设槽位、2 秒测试闪烁、5 ToggleSwitch、硬件摘要。

use std::time::{Duration, Instant};
use egui::{Align2, Color32, ColorImage, Pos2, Rect, Sense, TextureOptions};

use crate::ui::canvas::Canvas;
use crate::ui::main_state::MainState;
use crate::ui::main_win::enqueue;
use crate::core::worker::WriteKind;


const LX: f32 = crate::ui::dash::LEFT_X;
const LW: f32 = crate::ui::dash::LEFT_W;
const RX: f32 = crate::ui::dash::RIGHT_X;
const RW: f32 = crate::ui::dash::RIGHT_W;

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h % 360.0) as u32 / 60 {
        0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x),
        3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x),
    };
    [((r + m) * 255.0).clamp(0.0, 255.0) as u8,
     ((g + m) * 255.0).clamp(0.0, 255.0) as u8,
     ((b + m) * 255.0).clamp(0.0, 255.0) as u8]
}

/// 由 RGB 反推色相 H(0..360) 与饱和度 S(0..1)，用于色盘选色点定位
fn rgb_to_hsv(rgb: [u8; 3]) -> (f32, f32) {
    let [rr, gg, bb] = rgb;
    let max = rr.max(gg).max(bb).max(1) as f32;
    let (rn, gn, bn) = (rr as f32 / max, gg as f32 / max, bb as f32 / max);
    let cmax = rn.max(gn).max(bn);
    let cmin = rn.min(gn).min(bn);
    let d = cmax - cmin;
    let h = if d < 1e-4 { 0.0 } else if cmax == rn { ((gn - bn) / d).rem_euclid(6.0) * 60.0 }
        else if cmax == gn { ((bn - rn) / d + 2.0) * 60.0 } else { ((rn - gn) / d + 4.0) * 60.0 };
    (h, (d / cmax).max(0.0))
}

fn hsv_disc_texture(ctx: &egui::Context, radius: usize) -> egui::TextureHandle {
    // 色盘纹理只生成一次，避免每帧重建 152×152 ColorImage 并上传 GPU
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(egui::Id::new("clevo-hsv-disc-tex"))) {
        return tex;
    }
    let size = radius * 2;
    let mut img = ColorImage::filled([size, size], Color32::TRANSPARENT);
    let r = radius as f32;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - r;
            let dy = y as f32 + 0.5 - r;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= r + 0.5 {
                // 0° 在正右，逆时针色相环；边缘 1px alpha 羽化消除锯齿
                let deg = (-dy).atan2(dx).to_degrees().rem_euclid(360.0);
                let [rr, gg, bb] = hsv_to_rgb(deg, (dist / r).min(1.0), 1.0);
                let alpha = ((r + 0.5 - dist).clamp(0.0, 1.0) * 255.0) as u8;
                img.pixels[y * size + x] = Color32::from_rgba_unmultiplied(rr, gg, bb, alpha);
            }
        }
    }
    let tex = ctx.load_texture("clevo-hsv-disc", img, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("clevo-hsv-disc-tex"), tex.clone()));
    tex
}

pub fn paint(c: &mut Canvas, st: &mut MainState, snap: &crate::core::telemetry::TelemetrySnapshot) {
    // 测试闪烁状态由 RuntimeApp 统一还原（不修改用户原色）
    mode_panel(c, st, snap);
    bright_speed_panel(c, st);
    presets_panel(c, st);
    hsv_panel(c, st);
    device_panel(c, st);
    hardware_panel(c, st, snap);
}

fn mode_panel(c: &mut Canvas, st: &mut MainState, _snap: &crate::core::telemetry::TelemetrySnapshot) {
    let p = c.pal;
    c.panel(LX, 110.0, LW, 182.0, None);
    c.text("rgb.mode.label", LX + 14.0, 118, 50, 28, "模式", 12.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label)) in ["rgb.mode.0", "rgb.mode.1", "rgb.mode.2", "rgb.mode.3", "rgb.mode.4"]
        .iter().zip(["关闭", "静态", "波动", "呼吸", "循环"].iter()).enumerate() {
        if c.chip(id, LX + 70.0 + i as f32 * 70.0, 119, 62, 30, label, st.led_mode == i as i32, None, None) {
            st.led_mode = i as i32;
            st.led_preset = -1;
            st.log(format!("键盘灯模式：{}", label)); enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-mode"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
        }
    }
    let mode_name = ["关闭", "静态", "波动", "呼吸", "循环"][st.led_mode.clamp(0, 4) as usize];
    c.text_tip("rgb.mode.hint", LX + 70.0, 156, 300, 18,
        &format!("当前生效 · {}（颜色下方选择立即写入）", mode_name), 10.5, p.accent, false,
        Align2::LEFT_CENTER, "模式/颜色经 HID 7 字节 report 写入键盘灯，并同步到原厂 AppSettings page 2 镜像。");
    c.text("rgb.color.label", LX + 14.0, 194, 50, 28, "颜色", 12.0, p.text, false, Align2::LEFT_CENTER);
    // 6 种精致预设色（抗锯齿圆盘，与右侧 HEX/RGB 双向关联）
    let swatches: [[u8; 3]; 6] = [
        [232, 60, 60], [255, 140, 40], [255, 210, 50], [60, 215, 110], [55, 140, 245], [245, 247, 250],
    ];
    for (i, rgb) in swatches.iter().enumerate() {
        let r = c.r(LX + 72.0 + i as f32 * 38.0, 188, 30, 30);
        let active = st.led_swatch == i as i32;
        if active { c.circle(r.center(), 15.0, p.accent, None); }
        c.circle(r.center(), 12.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
            if active { Some(p.accent_text) } else { Some(p.border) });
        c.audit.push(&format!("rgb.swatch.{}", i), r);
        let resp = c.ui.interact(r, c.ui.id().with(format!("rgb.swatch.{}", i)), Sense::click());
        resp.clone().on_hover_text(format!("预设色 #{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));
        if resp.clicked() {
            st.led_rgb = *rgb; st.led_swatch = i as i32; st.led_preset = -1;
            st.log(format!("键盘灯颜色 #{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));
            enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-color");
            enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
        }
    }
    if c.chip("rgb.swatch.rainbow", LX + 306.0, 189, 54, 28, "彩虹", st.led_swatch == -1, None, None) {
        st.led_swatch = -1; st.led_preset = -1; st.log("键盘灯：彩虹（交给固件自己配色）");
        enqueue(None, WriteKind::Led, st.led_mode, st.led_reports([255, 0, 255]), "led-rainbow");
        enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
    }
    if c.chip("rgb.swatch.custom", LX + 368.0, 189, 62, 28, "自定义", st.led_swatch == -2, None, None) {
        st.led_swatch = -2; st.led_preset = -1; st.log("自定义取色：用右侧 HSV 色盘选任意纯色");
        enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-custom");
        enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
    }
    if st.led_swatch == -2 {
        c.circle(Pos2::new(LX + 376.0, 203.0), 4.0, Color32::from_rgb(st.led_rgb[0], st.led_rgb[1], st.led_rgb[2]), Some(p.text));
    }
    c.text_tip("rgb.color.hint", LX + 72.0, 222, LW - 86.0, 16,
        "预设色与右侧取色盘实时同步；自定义取色请点右侧 HSV 圆盘", 9.5, p.muted, false, Align2::LEFT_CENTER,
        "彩虹不是颜色值，走固件自己的调色板；自定义色从右侧 HSV 取色盘点/拖获得，立即写入 HID 帧。");

    if st.led_mode == 2 {
        c.text("rgb.dir.label", LX + 14.0, 246, 50, 28, "方向", 12.0, p.text, false, Align2::LEFT_CENTER);
        for (i, (id, label)) in ["rgb.dir.0", "rgb.dir.1", "rgb.dir.2", "rgb.dir.3"]
            .iter().zip(["右", "左", "上", "下"].iter()).enumerate() {
            if c.chip(id, LX + 70.0 + i as f32 * 70.0, 245, 62, 30, label, st.led_dir == i as i32, None, None) {
                st.led_dir = i as i32;
                st.led_preset = -1;
                st.log(format!("键盘灯方向：{}（波动）", label));
                enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-direction");
            }
        }
        c.text("rgb.dir.hint", LX + 360.0, 246, 70, 28, "色带滚过方向", 10.0, p.muted, false, Align2::LEFT_CENTER);
    } else {
        c.text_tip("rgb.dir.onlywave", LX + 14.0, 246, LW - 28.0, 28,
            "方向仅对「波动」模式生效", 10.5, p.muted, false, Align2::LEFT_CENTER,
            "选择“波动”模式后会出现 右/左/上/下 方向按钮；方向会立即写入 HID 帧并保存。");
    }
}

fn bright_speed_panel(c: &mut Canvas, st: &mut MainState) {
    let p = c.pal;
    c.panel(LX, 300.0, LW, 100.0, None);
    c.text("rgb.bright.label", LX + 14.0, 312, 60, 28, "亮度", 12.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label)) in ["rgb.bright.0", "rgb.bright.1", "rgb.bright.2"].iter().zip(["暗", "中", "亮"].iter()).enumerate() {
        if c.chip(id, LX + 86.0 + i as f32 * 70.0, 311, 62, 30, label, st.led_bright == i as i32, None, None) { st.led_bright = i as i32; st.led_preset = -1; st.log(format!("键盘灯亮度：{}", label)); enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-bright"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror"); }
    }
    c.text("rgb.speed.label", LX + 14.0, 356, 60, 28, "速度", 12.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label)) in ["rgb.speed.0", "rgb.speed.1", "rgb.speed.2"].iter().zip(["慢", "中", "快"].iter()).enumerate() {
        if c.chip(id, LX + 86.0 + i as f32 * 70.0, 355, 62, 30, label, st.led_speed == i as i32, None, None) { st.led_speed = i as i32; st.led_preset = -1; st.log(format!("键盘灯速度：{}", label)); enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-speed"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror"); }
    }
}

fn presets_panel(c: &mut Canvas, st: &mut MainState) {
    let p = c.pal;
    c.panel(LX, 408.0, LW, 176.0, None);
    c.text("rgb.presets.label", LX + 14.0, 418, 72, 28, "快捷预设", 12.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label, mode, bright, speed)) in [
        ("rgb.preset.0", "暗夜微光", 1, 0, 0),
        ("rgb.preset.1", "单色常亮", 1, 2, 1),
        ("rgb.preset.2", "游戏联动", 2, 2, 2),
    ].iter().enumerate() {
        if c.chip(id, LX + 94.0 + i as f32 * 100.0, 417, 92, 30, label, st.led_preset == i as i32, None, None) {
            st.led_mode = *mode; st.led_bright = *bright; st.led_speed = *speed;
            st.led_preset = i as i32;
            st.log(format!("快捷预设：{}", label)); enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-preset"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
        }
    }
    c.text_tip("rgb.presets.hint", LX + 94.0, 452, 320, 18,
        "灯效无软件读回，请以实机键盘为准", 10.0, p.muted, false, Align2::LEFT_CENTER,
        "原厂 ITE 829X HID（048D:8910 / 0xFF89:0xCC），7 字节 feature report，亮度上限 10/10；模式可从 AppSettings page2 镜像核对，颜色本身无软件读回。");
    if c.outlined_chip("rgb.reinject", LX + 14.0, 526, 108, 28, "重新注入灯效") {
        st.log("键盘灯已重新注入（从 settings.json / EC 镜像恢复）");
        enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-reinject");
        enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
    }
    c.text_tip("rgb.reinject.hint", LX + 130.0, 526, LW - 144.0, 28,
        "断电/睡眠后自动熄灭，可手动唤醒", 9.5, p.muted, false, Align2::LEFT_CENTER,
        "灯控芯片断电或 S3 唤醒会失忆；程序启动时按 settings.json→EC 镜像注入，停摆 ≥45s 自动重注入，也可点左侧按钮立即重新注入。");
}

fn hsv_panel(c: &mut Canvas, st: &mut MainState) {
    let p = c.pal;
    c.panel(RX, 110.0, RW, 182.0, None);
    c.text("rgb.hsv.title", RX + 12.0, 116, 220, 20, "HSV 取色工坊 · BetterRGB", 12.5, p.text, false, Align2::LEFT_CENTER);
    let center = Pos2::new(RX + 96.0, 212.0);
    let radius = 76.0;
    let tex = hsv_disc_texture(c.ui.ctx(), 76);
    c.ui.painter().image(tex.id(), c.r(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0),
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), Color32::WHITE);
    let disc_rect = c.r(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0);
    c.audit.push("rgb.hsv.disc", disc_rect);
    // 选色指示点
    let [rr, gg, bb] = st.led_rgb;
    let (h, s) = rgb_to_hsv(st.led_rgb);
    let marker = Pos2::new(center.x + s * radius * (h.to_radians()).cos(),
        center.y - s * radius * (h.to_radians()).sin());
    c.circle(marker, 5.0, Color32::from_rgb(rr, gg, bb), Some(Color32::WHITE));

    let disc_resp = c.ui.interact(disc_rect, c.ui.id().with("rgb.hsv.disc"), Sense::click() | Sense::drag());
    if disc_resp.dragged_by(egui::PointerButton::Primary) || disc_resp.clicked() {
        if let Some(pos) = c.ui.input(|i| i.pointer.interact_pos()) {
            let dx = pos.x - center.x;
            let dy = pos.y - center.y;
            let dist = (dx * dx + dy * dy).sqrt().min(radius);
            let deg = (-dy).atan2(dx).to_degrees().rem_euclid(360.0);
            st.led_rgb = hsv_to_rgb(deg, dist / radius, 1.0);
            st.led_swatch = -2;
            st.led_preset = -1;
        }
    }
    // 拖动过程中只做界面预览；松手/单击才入队。否则每帧一次完整灯效 + 镜像会堆积写入队列。
    if disc_resp.drag_stopped() || disc_resp.clicked() {
        st.led_swatch = -2;
        st.log(format!("HSV 取色 #{:02X}{:02X}{:02X}", st.led_rgb[0], st.led_rgb[1], st.led_rgb[2]));
        enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-hsv");
        enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
    }
    let [rr, gg, bb] = st.led_rgb;

    let hx = RX + 190.0;
    c.text("rgb.hex.swatch", hx, 160, 24, 24, "", 1.0, p.text, false, Align2::LEFT_CENTER);
    c.ui.painter().rect_filled(c.r(hx, 160, 24, 24), 5.0, Color32::from_rgb(rr, gg, bb));
    c.ui.painter().rect_stroke(c.r(hx, 160, 24, 24), 5.0, egui::Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    c.text("rgb.hex.text", hx + 32.0, 158, 140, 24,
        &format!("#{:02X}{:02X}{:02X}", rr, gg, bb), 15.0, p.text, true, Align2::LEFT_CENTER);
    c.text("rgb.rgb.text", hx + 32.0, 186, 180, 18,
        &format!("R {:>3}  G {:>3}  B {:>3}", rr, gg, bb), 10.5, p.muted, true, Align2::LEFT_CENTER);
    c.text_tip("rgb.hsv.hint1", hx, 212, RW - 202.0, 24,
        &format!("H {:.0}° · S {:.0}%  |  点/拖色盘取色", h, s * 100.0), 10.5, p.text, false,
        Align2::LEFT_CENTER, "色盘实时显示色相 H 与饱和度 S；与左侧「自定义」双向联动，写入后立即生效。");
    let blinking = st.test_blink_until.is_some();
    if c.outlined_chip("rgb.test.blink", hx, 244, 84, 28,
        if blinking { "闪烁中" } else { "测试闪烁" }) && !blinking {
        st.test_blink_until = Some(Instant::now() + Duration::from_secs(2));
        st.log("2 秒白亮测试闪烁，结束后自动还原原色");
        enqueue(None, WriteKind::Led, st.led_mode, st.led_test_reports(), "led-test-blink");
    }
}

fn device_panel(c: &mut Canvas, st: &mut MainState) {
    let p = c.pal;
    c.panel(RX, 300.0, RW, 196.0, None);
    c.text("rgb.dev.title", RX + 14.0, 308, 160, 20, "快捷设备开关", 12.5, p.text, false, Align2::LEFT_CENTER);
    c.text("rgb.dev.live", RX + RW - 150.0, 308, 136, 20, "状态自动读回", 9.5, p.muted, false, Align2::RIGHT_CENTER);
    let items = [
        ("触控板", "注册表 + 原厂通知"),
        ("Win 键", "误触不会切走游戏"),
        ("FnLock", "F1-F12 免按 Fn"),
        ("Win/Fn", "左下两键对调"),
        ("数字键盘", "系统 NumLock"),
    ];
    for (i, (label, hint)) in items.iter().enumerate() {
        let y = 332.0 + i as f32 * 29.0;
        c.text(&format!("rgb.dev.{}.label", i), RX + 14.0, y, 90, 26, label, 11.0, p.text, false, Align2::LEFT_CENTER);
        if c.toggle(&format!("rgb.dev.{}.tog", i), RX + 106.0, y + 4.0, 38, 18, st.dev_toggles[i]) {
            st.dev_toggles[i] = !st.dev_toggles[i];
            st.dev_edit_at = Some(Instant::now());
            st.log(format!("{}：{}", label, if st.dev_toggles[i] { "开" } else { "关" }));
            match i {
                0 => enqueue(None, WriteKind::Touchpad, st.dev_toggles[0] as i32, vec![], "touchpad"),
                4 => enqueue(None, WriteKind::NumLock, st.dev_toggles[4] as i32, vec![], "numlock"),
                1..=3 => enqueue(None, WriteKind::Keyboard, 0, vec![st.dev_toggles[2] as u8, st.dev_toggles[1] as u8, st.dev_toggles[3] as u8], "keyboard-setting"),
                _ => {}
            }
        }
        c.text(&format!("rgb.dev.{}.hint", i), RX + 200.0, y, RW - 214.0, 26, hint, 10.0, p.muted, false, Align2::RIGHT_CENTER);
    }
    c.line(Pos2::new(RX + 14.0, 476.0), Pos2::new(RX + RW - 14.0, 476.0), p.border, 0.8);
    c.icon_check(Pos2::new(RX + 20.0, 487.0), 10.0, p.good);
    c.text_tip("rgb.dev.status", RX + 28.0, 478, RW - 42.0, 18,
        "灯控已就绪 · 断电/睡眠自动重注入", 10.0, p.muted, false, Align2::LEFT_CENTER,
        "灯效配置保存在 settings.json；灯控芯片断电或 S3 唤醒会失忆，程序自动按 settings.json -> EC 镜像重新注入。");
}

/// 硬件摘要 + 一键复制配置（从电池与系统页移到灯效与外设页右下角）
fn hardware_panel(c: &mut Canvas, st: &mut MainState, snap: &crate::core::telemetry::TelemetrySnapshot) {
    let p = c.pal;
    c.panel(RX, 504.0, RW, 80.0, None);
    c.text("rgb.hw.title", RX + 14.0, 510, 120, 24, "硬件摘要", 12.5, p.text, false, Align2::LEFT_CENTER);
    if c.outlined_chip("rgb.hw.copy", RX + RW - 118.0, 509, 104, 28, "一键复制配置") {
        let raw = format!(
        "ClevoHelper v2.2.7 · COLORFUL X17 Pro Max (X370SN)\nCPU {:?}°C · GPU {:?}°C · 电池 {:?}%\n电源模式 {} · 风扇模式 {} · 充电窗口 {}%→{}%\n主题 {} · 小窗 {} · 自启 {}",
            snap.cpu_temp.map(|v| v.round()), snap.gpu_temp.map(|v| v.round()),
            snap.battery_percent.map(|v| v.round()), st.power_mode, st.fan_mode,
            st.charge_start, st.charge_stop, if st.dark { "dark" } else { "light" },
            st.sys_toggles[2], st.sys_toggles[0]
        );
        let redacted = crate::core::os::redact_text(&raw, "");
        match crate::core::os::set_clipboard_text(&redacted) {
            Ok(()) => st.log("脱敏硬件摘要已复制到剪贴板"),
            Err(e) => st.log(format!("复制失败：{}", e)),
        }
    }
    c.text("rgb.hw.cpu", RX + 14.0, 539, RW - 28.0, 15,
        "CPU i9-13900HX · 32 GB · X17 Pro Max · BIOS 1.07.10TCOLO", 9.5, p.text, false, Align2::LEFT_CENTER);
    c.text("rgb.hw.os", RX + 14.0, 556, RW - 28.0, 15,
        "SN NKX370SNVG0000003C00530 · Windows 11 Home China 10.0.26300", 9.5, p.muted, false, Align2::LEFT_CENTER);
}

#[cfg(test)]
mod tests {
    use super::{hsv_to_rgb, rgb_to_hsv};

    #[test]
    fn hsv_primary_colors_are_exact() {
        assert_eq!(hsv_to_rgb(0.0, 1.0, 1.0), [255, 0, 0]);
        assert_eq!(hsv_to_rgb(120.0, 1.0, 1.0), [0, 255, 0]);
        assert_eq!(hsv_to_rgb(240.0, 1.0, 1.0), [0, 0, 255]);
        assert_eq!(hsv_to_rgb(360.0, 1.0, 1.0), [255, 0, 0]);
        assert_eq!(hsv_to_rgb(0.0, 0.0, 1.0), [255, 255, 255]);
        assert_eq!(hsv_to_rgb(0.0, 1.0, 0.0), [0, 0, 0]);
    }

    #[test]
    fn rgb_to_hsv_roundtrips_primary_hues() {
        let (h, s) = rgb_to_hsv([255, 0, 0]);
        assert_eq!(h, 0.0);
        assert_eq!(s, 1.0);
        let (h, s) = rgb_to_hsv([0, 255, 0]);
        assert_eq!(h, 120.0);
        assert_eq!(s, 1.0);
        let (h, s) = rgb_to_hsv([0, 0, 255]);
        assert_eq!(h, 240.0);
        assert_eq!(s, 1.0);
        let (_, s) = rgb_to_hsv([128, 128, 128]);
        assert_eq!(s, 0.0);
        let (_, s) = rgb_to_hsv([0, 0, 0]);
        assert_eq!(s, 0.0);
    }
}

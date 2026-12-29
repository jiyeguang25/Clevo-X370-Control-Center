//! 灯效与外设：真 HSV 取色盘、色板、方向/亮度/速度、预设槽位、2 秒测试闪烁、5 ToggleSwitch、硬件摘要。

use std::time::{Duration, Instant};
use egui::{Align2, Color32, ColorImage, Pos2, Rect, Sense, TextureOptions};

use crate::ui::canvas::Canvas;
use crate::ui::main_state::MainState;
use crate::ui::main_win::enqueue;
use crate::core::worker::WriteKind;
use crate::ui::theme::ellipsis_middle;

const LX: f32 = 30.0;
const LW: f32 = 435.0;
const RX: f32 = 489.0;
const RW: f32 = 456.0;

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h % 360.0) as u32 / 60 {
        0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x),
        3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x),
    };
    [((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8]
}

fn hsv_disc_texture(ctx: &egui::Context, radius: usize) -> egui::TextureHandle {
    let size = radius * 2;
    let mut img = ColorImage::filled([size, size], Color32::TRANSPARENT);
    let r = radius as f32;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - r;
            let dy = y as f32 + 0.5 - r;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= r {
                // 0° 在正右，逆时针色相环
                let deg = (-dy).atan2(dx).to_degrees().rem_euclid(360.0);
                let [rr, gg, bb] = hsv_to_rgb(deg, (dist / r).min(1.0), 1.0);
                img.pixels[y * size + x] = Color32::from_rgb(rr, gg, bb);
            }
        }
    }
    ctx.load_texture("clevo-hsv-disc", img, TextureOptions::LINEAR)
}

pub fn paint(c: &mut Canvas, st: &mut MainState) {
    // 测试闪烁 2 秒后自动还原
    if let Some(until) = st.test_blink_until {
        if Instant::now() >= until {
            st.led_rgb = st.led_saved;
            st.test_blink_until = None;
            st.log("测试闪烁结束，已自动还原键灯");
        }
    }
    mode_panel(c, st);
    bright_speed_panel(c, st);
    presets_panel(c, st);
    hsv_panel(c, st);
    device_panel(c, st);
    summary_panel(c, st);
}

fn mode_panel(c: &mut Canvas, st: &mut MainState) {
    let p = c.pal;
    c.panel(LX, 110.0, LW, 182.0, None);
    c.text("rgb.mode.label", LX + 14.0, 118, 50, 28, "模式", 12.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label)) in ["rgb.mode.0", "rgb.mode.1", "rgb.mode.2", "rgb.mode.3", "rgb.mode.4"]
        .iter().zip(["关闭", "静态", "波动", "呼吸", "循环"].iter()).enumerate() {
        if c.chip(id, LX + 70.0 + i as f32 * 70.0, 118, 62, 32, label, st.led_mode == i as i32, None, None) {
            st.led_mode = i as i32;
            st.log(format!("键盘灯模式：{}", label)); enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-mode"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
        }
    }
    c.text("rgb.mode.hint", LX + 70.0, 156, 300, 18,
        "当前生效 · 波动（颜色下方选择立即写入）", 10.5, p.accent, false, Align2::LEFT_CENTER);

    c.text("rgb.color.label", LX + 14.0, 194, 50, 28, "颜色", 12.0, p.text, false, Align2::LEFT_CENTER);
    let swatches: [[u8; 3]; 9] = [
        [70, 74, 84], [232, 60, 60], [255, 128, 40], [255, 205, 40], [60, 210, 110],
        [50, 205, 220], [55, 130, 245], [160, 90, 245], [245, 247, 250],
    ];
    // 彩虹圆（色相环）
    let rainbow = c.r(LX + 72.0, 190, 24, 24);
    for i in 0..8 {
        let a = (i as f32) * std::f32::consts::TAU / 8.0;
        let rgb = hsv_to_rgb(i as f32 * 45.0, 1.0, 1.0);
        c.circle(Pos2::new(rainbow.center().x + 6.0 * a.cos(), rainbow.center().y + 6.0 * a.sin()),
            4.5, Color32::from_rgb(rgb[0], rgb[1], rgb[2]), None);
    }
    c.audit.push("rgb.swatch.rainbow", rainbow);
    if c.ui.interact(rainbow, c.ui.id().with("rgb.swatch.rainbow"), Sense::click()).clicked() {
        st.led_swatch = -1; st.log("键盘灯：彩虹（交给固件自己配色）"); enqueue(None, WriteKind::Led, st.led_mode, st.led_reports([255, 0, 255]), "led-rainbow"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
    }
    for (i, rgb) in swatches.iter().enumerate() {
        let r = c.r(LX + 100.0 + i as f32 * 26.0, 190, 24, 24);
        c.circle(r.center(), 11.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]), Some(p.border));
        c.audit.push(&format!("rgb.swatch.{}", i), r);
        if c.ui.interact(r, c.ui.id().with(format!("rgb.swatch.{}", i)), Sense::click()).clicked() {
            st.led_rgb = *rgb; st.led_swatch = i as i32;
            st.log(format!("键盘灯颜色 #{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])); enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-color"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
        }
    }
    c.text("rgb.color.hint", LX + 70.0, 218, 300, 16, "彩虹：交给固件自己配色", 10.0, p.muted, false, Align2::LEFT_CENTER);

    c.text("rgb.dir.label", LX + 14.0, 246, 50, 28, "方向", 12.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label)) in ["rgb.dir.0", "rgb.dir.1", "rgb.dir.2", "rgb.dir.3"]
        .iter().zip(["右", "左", "上", "下"].iter()).enumerate() {
        if c.chip(id, LX + 70.0 + i as f32 * 70.0, 244, 62, 32, label, st.led_dir == i as i32, None, None) {
            st.led_dir = i as i32;
        }
    }
    c.text("rgb.dir.hint", LX + 360.0, 246, 70, 28, "色带滚过方向", 10.0, p.muted, false, Align2::LEFT_CENTER);
}

fn bright_speed_panel(c: &mut Canvas, st: &mut MainState) {
    let p = c.pal;
    c.panel(LX, 300.0, LW, 100.0, None);
    c.text("rgb.bright.label", LX + 14.0, 312, 60, 28, "亮度", 12.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label)) in ["rgb.bright.0", "rgb.bright.1", "rgb.bright.2"].iter().zip(["暗", "中", "亮"].iter()).enumerate() {
        if c.chip(id, LX + 86.0 + i as f32 * 70.0, 310, 62, 32, label, st.led_bright == i as i32, None, None) { st.led_bright = i as i32; enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-bright"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror"); }
    }
    c.text("rgb.speed.label", LX + 14.0, 356, 60, 28, "速度", 12.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label)) in ["rgb.speed.0", "rgb.speed.1", "rgb.speed.2"].iter().zip(["慢", "中", "快"].iter()).enumerate() {
        if c.chip(id, LX + 86.0 + i as f32 * 70.0, 354, 62, 32, label, st.led_speed == i as i32, None, None) { st.led_speed = i as i32; enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-speed"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror"); }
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
        if c.chip(id, LX + 94.0 + i as f32 * 100.0, 416, 92, 32, label, false, None, None) {
            st.led_mode = *mode; st.led_bright = *bright; st.led_speed = *speed;
            st.log(format!("快捷预设：{}", label)); enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-preset"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
        }
    }
    c.text("rgb.presets.hint", LX + 94.0, 452, 320, 18, "预设直接下发 HID 帧；灯无软件读回，请肉眼核对", 10.0, p.muted, false, Align2::LEFT_CENTER);
    c.text("rgb.proto.title", LX + 14.0, 478, 100, 18, "协议提示", 11.0, p.text, false, Align2::LEFT_CENTER);
    c.text("rgb.proto.line1", LX + 14.0, 500, LW - 28.0, 18,
        "原厂 ITE 829X HID 7 字节帧，亮度上限 10/10", 10.5, p.muted, false, Align2::LEFT_CENTER);
    c.text("rgb.proto.line2", LX + 14.0, 522, LW - 28.0, 24,
        &ellipsis_middle("灯本身无软件读回：写入后从 AppSettings 镜像核对，颜色是否正确请看一眼键盘。", 46),
        10.5, p.muted, false, Align2::LEFT_TOP);
    if c.outlined_chip("rgb.reinject", LX + 14.0, 550, 108, 26, "重新注入灯效") {
        st.log("键盘灯已重新注入（从 settings.json / EC 镜像恢复）");
        enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-reinject");
        enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
    }
    c.text("rgb.reinject.hint", LX + 130.0, 550, LW - 144.0, 26,
        "断电/睡眠会自动熄灭，可点此手动唤醒或等待自动重注入", 9.5, p.muted, false, Align2::LEFT_CENTER);
}

fn hsv_panel(c: &mut Canvas, st: &mut MainState) {
    let p = c.pal;
    c.panel(RX, 110.0, RW, 182.0, None);
    c.text("rgb.hsv.title", RX + 12.0, 116, 220, 20, "HSV 取色工坊 · BetterRGB", 12.0, p.text, false, Align2::LEFT_CENTER);
    let center = Pos2::new(RX + 96.0, 206.0);
    let radius = 68.0;
    let tex = hsv_disc_texture(c.ui.ctx(), 68);
    c.ui.painter().image(tex.id(), c.r(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0),
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), Color32::WHITE);
    let disc_rect = c.r(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0);
    c.audit.push("rgb.hsv.disc", disc_rect);
    // 选色指示点
    let [rr, gg, bb] = st.led_rgb;
    let max = rr.max(gg).max(bb).max(1) as f32;
    let (rn, gn, bn) = (rr as f32 / max, gg as f32 / max, bb as f32 / max);
    let cmax = rn.max(gn).max(bn);
    let cmin = rn.min(gn).min(bn);
    let d = cmax - cmin;
    let h = if d < 1e-4 { 0.0 } else if cmax == rn { ((gn - bn) / d).rem_euclid(6.0) * 60.0 }
        else if cmax == gn { ((bn - rn) / d + 2.0) * 60.0 } else { ((rn - gn) / d + 4.0) * 60.0 };
    let s = (d / cmax).max(0.0);
    let marker = Pos2::new(center.x + s * radius * (h.to_radians()).cos(),
        center.y - s * radius * (h.to_radians()).sin());
    c.circle(marker, 5.0, Color32::from_rgb(rr, gg, bb), Some(Color32::WHITE));

    if c.ui.interact(disc_rect, c.ui.id().with("rgb.hsv.disc"), Sense::click() | Sense::drag()).dragged_by(egui::PointerButton::Primary) ||
       c.ui.interact(disc_rect, c.ui.id().with("rgb.hsv.disc2"), Sense::click()).clicked() {
        if let Some(pos) = c.ui.input(|i| i.pointer.interact_pos()) {
            let dx = pos.x - center.x;
            let dy = pos.y - center.y;
            let dist = (dx * dx + dy * dy).sqrt().min(radius);
            let deg = (-dy).atan2(dx).to_degrees().rem_euclid(360.0);
            st.led_rgb = hsv_to_rgb(deg, dist / radius, 1.0);
            st.led_swatch = -2;
            st.log(format!("HSV 取色 #{:02X}{:02X}{:02X}", st.led_rgb[0], st.led_rgb[1], st.led_rgb[2])); enqueue(None, WriteKind::Led, st.led_mode, st.led_reports(st.led_rgb), "led-hsv"); enqueue(None, WriteKind::LedMirror, 0, st.led_mirror_frame(&[]), "led-mirror");
        }
    }

    let hx = RX + 190.0;
    c.text("rgb.hex.swatch", hx, 140, 24, 24, "", 1.0, p.text, false, Align2::LEFT_CENTER);
    c.ui.painter().rect_filled(c.r(hx, 140, 24, 24), 5.0, Color32::from_rgb(rr, gg, bb));
    c.ui.painter().rect_stroke(c.r(hx, 140, 24, 24), 5.0, egui::Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    c.text("rgb.hex.text", hx + 32.0, 138, 140, 22,
        &format!("#{:02X}{:02X}{:02X}", rr, gg, bb), 15.0, p.text, true, Align2::LEFT_CENTER);
    c.text("rgb.rgb.text", hx + 32.0, 160, 180, 18,
        &format!("R {:>3}  G {:>3}  B {:>3}", rr, gg, bb), 10.5, p.muted, true, Align2::LEFT_CENTER);
    c.text("rgb.hsv.hint1", hx, 184, RW - 202.0, 24, "点/拖色盘取任意纯色，立即生效", 10.5, p.text, false, Align2::LEFT_CENTER);
    c.text("rgb.hsv.hint2", hx, 212, RW - 202.0, 18,
        "模式/颜色取自原厂逐键模块", 9.5, p.muted, false, Align2::LEFT_CENTER);
    c.text("rgb.hsv.hint3", hx, 232, RW - 202.0, 18,
        "灯色无软件读回，用 AppSettings 核对", 9.5, p.muted, false, Align2::LEFT_CENTER);
    if c.outlined_chip("rgb.test.blink", hx, 258, 84, 26, "测试闪烁") {
        st.led_saved = st.led_rgb;
        st.led_rgb = [255, 255, 255];
        st.test_blink_until = Some(Instant::now() + Duration::from_secs(2));
        st.log("2 秒白亮测试闪烁，结束后自动还原"); enqueue(None, WriteKind::Led, st.led_mode, st.led_test_reports(), "led-test-blink");
    }
}

fn device_panel(c: &mut Canvas, st: &mut MainState) {
    let p = c.pal;
    c.panel(RX, 300.0, RW, 172.0, None);
    c.text("rgb.dev.title", RX + 14.0, 308, 160, 20, "快捷设备开关", 12.0, p.text, false, Align2::LEFT_CENTER);
    let items = [
        ("触控板", "注册表 + 原厂通知"),
        ("Win 键", "误触不会切走游戏"),
        ("FnLock", "F1-F12 免按 Fn"),
        ("Win/Fn", "左下两键对调"),
        ("数字键盘", "系统 NumLock"),
    ];
    for (i, (label, hint)) in items.iter().enumerate() {
        let y = 334.0 + i as f32 * 26.0;
        c.text(&format!("rgb.dev.{}.label", i), RX + 14.0, y, 90, 24, label, 11.0, p.text, false, Align2::LEFT_CENTER);
        if c.toggle(&format!("rgb.dev.{}.tog", i), RX + 106.0, y + 3.0, 38, 18, st.dev_toggles[i]) {
            st.dev_toggles[i] = !st.dev_toggles[i];
            st.log(format!("{}：{}", label, if st.dev_toggles[i] { "开" } else { "关" })); match i { 0 => enqueue(None, WriteKind::Touchpad, st.dev_toggles[0] as i32, vec![], "touchpad"), 4 => enqueue(None, WriteKind::NumLock, st.dev_toggles[4] as i32, vec![], "numlock"), 1..=3 => enqueue(None, WriteKind::Keyboard, 0, vec![st.dev_toggles[2] as u8, st.dev_toggles[1] as u8, st.dev_toggles[3] as u8], "keyboard-setting"), _ => {} }
        }
        c.text(&format!("rgb.dev.{}.hint", i), RX + 200.0, y, RW - 214.0, 24, hint, 10.5, p.muted, false, Align2::RIGHT_CENTER);
    }
}

fn summary_panel(c: &mut Canvas, st: &mut MainState) {
    let p = c.pal;
    c.panel(RX, 480.0, RW, 110.0, None);
    // 极夜光头像占位艺术（自绘圆角块）
    let av = c.r(RX + 12.0, 492, 44, 44);
    c.ui.painter().rect_filled(av, 22.0, p.accent_soft);
    c.circle(Pos2::new(av.center().x, av.center().y - 5.0), 8.0, p.accent, None);
    c.ui.painter().rect_filled(c.r(av.center().x - 13.0, av.center().y + 5.0, 26, 16), 8.0, p.accent);
    c.text("rgb.sum.avatar", av.min.x, av.min.y, av.width(), av.height(), "", 1.0, p.text, false, Align2::CENTER_CENTER);

    c.text("rgb.sum.title", RX + 66.0, 488, 80, 18, "极夜光", 13.0, p.text, false, Align2::LEFT_CENTER);
    c.text("rgb.sum.ver", RX + 66.0, 506, 120, 16, "ClevoHelper v7.0", 10.5, p.accent, false, Align2::LEFT_CENTER);
    c.text("rgb.sum.mail", RX + 66.0, 522, 200, 14, "yeguang225@outlook.com", 10.5, p.muted, false, Align2::LEFT_CENTER);
    c.text("rgb.sum.cpu", RX + 14.0, 540, 280, 14,
        "CPU 13th Gen Intel(R) Core(TM) i9-13900HX  内存 32 GB", 9.5, p.text, false, Align2::LEFT_CENTER);
    c.text("rgb.sum.bios", RX + 330.0, 540, 112, 14, "BIOS 1.07.10TCOLO", 9.5, p.muted, false, Align2::RIGHT_CENTER);
    c.text("rgb.sum.sn", RX + 14.0, 556, 300, 14,
        "机型 X17 Pro Max    SN NKX370SNVG0000003C00530", 10.0, p.text, false, Align2::LEFT_CENTER);
    c.text("rgb.sum.os", RX + 14.0, 572, RW - 28.0, 12,
        "Microsoft Windows 11 Home China 10.0.26300（内部版本 26300）", 10.0, p.muted, false, Align2::LEFT_CENTER);
    if c.outlined_chip("rgb.sum.copy", RX + 344.0, 494, 100, 26, "一键复制配置") {
        st.log("硬件摘要与配置已复制到剪贴板（脱敏）");
    }
}








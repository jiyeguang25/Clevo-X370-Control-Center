//! 仪表盘（v7.1 减负重排）：16px 内边距 / 12px 间距 / 上 1:1.15 / 下 0.95:1.25。

use egui::{Align2, Pos2};
use std::sync::Arc;

use crate::core::telemetry::TelemetrySnapshot;
use crate::core::worker::{WriteKind, Worker};
use crate::ui::canvas::Canvas;
use crate::ui::main_state::MainState;
use crate::ui::main_win::enqueue;

pub const LEFT_X: f32 = 16.0;
pub const LEFT_W: f32 = 435.0;
pub const RIGHT_X: f32 = 463.0;
pub const RIGHT_W: f32 = 501.0;
pub const BOT_LEFT_X: f32 = 16.0;
pub const BOT_LEFT_W: f32 = 404.0;
pub const BOT_RIGHT_X: f32 = 432.0;
pub const BOT_RIGHT_W: f32 = 532.0;
pub const TOP_Y: f32 = 104.0;
pub const BOT_Y: f32 = 324.0;
pub const BOT_H: f32 = 260.0;

pub fn paint(c: &mut Canvas, st: &mut MainState, snap: &TelemetrySnapshot, worker: Option<&Arc<Worker>>) {
    core_card(c, st, snap, true);
    core_card(c, st, snap, false);
    fan_power_panel(c, st, snap, worker);
    power_profiles(c, st, worker);
    scenes(c, st, worker);
    c.panel(BOT_RIGHT_X, BOT_Y, BOT_RIGHT_W, BOT_H, None);
    segment_tabs(c, st);
    match st.dash_seg {
        0 => super::curve::paint(c, st, snap, worker),
        1 => super::curve::gpu_segment(c, st, worker),
        _ => super::curve::storage_segment(c, st, snap),
    }
}

fn core_card(c: &mut Canvas, _st: &mut MainState, snap: &TelemetrySnapshot, cpu: bool) {
    let (x, y, h) = (LEFT_X, if cpu { TOP_Y } else { TOP_Y + 110.0 }, 98.0);
    let p = c.pal;
    let tag = if cpu { "cpu" } else { "gpu" };
    c.panel(x, y, LEFT_W, h, None);

    let temp = if cpu { snap.cpu_temp } else { snap.gpu_temp };
    let util = if cpu { snap.cpu_util } else { snap.gpu_util };
    let mhz = if cpu { snap.cpu_mhz } else { snap.gpu_mhz };
    let watts = if cpu { snap.cpu_watts } else { snap.gpu_watts };
    let rpm = if cpu { snap.cpu_fan_rpm } else { snap.gpu_fan_rpm };
    let duty = if cpu { snap.cpu_fan_duty } else { snap.gpu_fan_duty };
    let tcol = if cpu { p.accent_blue } else { p.accent_green };

    c.circle(Pos2::new(x + 15.0, y + 13.0), 3.5, tcol, None);
    let title = if cpu { "CPU  ·  i9-13900HX" } else { "GPU  ·  RTX 4080 Laptop" };
    c.text(&format!("dash.{}.title", tag), x + 24.0, y + 5.0, 250.0, 16.0,
        title, 11.5, p.text, false, Align2::LEFT_CENTER);
    c.text(&format!("dash.{}.badge", tag), x + LEFT_W - 100.0, y + 5.0, 88.0, 16.0,
        if cpu { "i9 HX" } else { "dGPU 独显" }, 10.0, p.muted, false, Align2::RIGHT_CENTER);
    c.line(Pos2::new(x + 12.0, y + 24.0), Pos2::new(x + LEFT_W - 12.0, y + 24.0), p.border, 0.8);

    let cols = [x + 12.0, x + 155.0, x + 298.0];
    c.line(Pos2::new(x + 146.0, y + 30.0), Pos2::new(x + 146.0, y + 68.0), p.border, 0.7);
    c.line(Pos2::new(x + 289.0, y + 30.0), Pos2::new(x + 289.0, y + 68.0), p.border, 0.7);

    c.text(&format!("dash.{}.temp", tag), cols[0], y + 27.0, 125.0, 28.0,
        &format!("{}°C", temp.unwrap_or(0.0).round() as i32), 24.0, tcol, true, Align2::LEFT_CENTER);
    c.text(&format!("dash.{}.tlabel", tag), cols[0], y + 55.0, 60.0, 13.0,
        "温度", 10.0, p.muted, false, Align2::LEFT_CENTER);
    c.bar(&format!("dash.{}.tbar", tag), cols[0], y + 69.0, 112.0, 3.0,
        (temp.unwrap_or(0.0) / 100.0) as f32, tcol);

    c.text(&format!("dash.{}.mhz", tag), cols[1], y + 27.0, 125.0, 28.0,
        &format!("{:.2} GHz", mhz.unwrap_or(0.0) / 1000.0), 19.0, p.text, true, Align2::LEFT_CENTER);
    c.text(&format!("dash.{}.mlabel", tag), cols[1], y + 55.0, 80.0, 13.0,
        "有效频率", 10.0, p.muted, false, Align2::LEFT_CENTER);

    c.text(&format!("dash.{}.w", tag), cols[2], y + 27.0, 125.0, 28.0,
        &format!("{:.1} W", watts.unwrap_or(0.0)), 19.0, p.text, true, Align2::LEFT_CENTER);
    c.text(&format!("dash.{}.wlabel", tag), cols[2], y + 55.0, 80.0, 13.0,
        if cpu { "封装功耗" } else { "显卡功耗" }, 10.0, p.muted, false, Align2::LEFT_CENTER);

    let by = y + 77.0;
    c.text(&format!("dash.{}.load", tag), x + 12.0, by, 92.0, 15.0,
        &format!("负载 {}%", util.unwrap_or(0.0).round() as i32), 10.5, p.text, true, Align2::LEFT_CENTER);
    c.bar(&format!("dash.{}.ubar", tag), x + 108.0, by + 5.0, 38.0, 5.0,
        (util.unwrap_or(0.0) / 100.0) as f32, tcol);
    c.text(&format!("dash.{}.fan", tag), x + 158.0, by, 142.0, 15.0,
        &format!("风扇 {} RPM", rpm.unwrap_or(0.0).round() as i32), 10.5, p.text, true, Align2::LEFT_CENTER);
    c.text(&format!("dash.{}.duty", tag), x + 310.0, by, 42.0, 15.0,
        &format!("{}%", duty.unwrap_or(0.0).round() as i32), 10.5, p.muted, true, Align2::RIGHT_CENTER);
    c.bar(&format!("dash.{}.dbar", tag), x + 358.0, by + 5.0, 65.0, 5.0,
        (duty.unwrap_or(0.0) / 100.0) as f32, tcol);
}

fn fan_power_panel(c: &mut Canvas, st: &mut MainState, _snap: &TelemetrySnapshot, worker: Option<&Arc<Worker>>) {
    let (x, y, w, h) = (BOT_LEFT_X, BOT_Y, BOT_LEFT_W, BOT_H);
    let p = c.pal;
    c.panel(x, y, w, h, None);
    c.text("dash.fan.label", x + 12.0, y + 14.0, 44.0, 26.0, "风扇", 12.5, p.text, false, Align2::LEFT_CENTER);
    let mut bx = x + 62.0;
    if c.chip("dash.fan.auto", bx, y + 10.0, 62.0, 32.0, "自动", st.fan_mode == 0, None, None) {
        st.fan_mode = 0; st.log("风扇：自动"); enqueue(worker, WriteKind::Fan, 0, vec![], "fan-auto");
    }
    bx += 72.0;
    if c.chip("dash.fan.max", bx, y + 10.0, 62.0, 32.0, "最大", st.fan_mode == 1, None, None) {
        st.fan_mode = 1; st.log("风扇：最大"); enqueue(worker, WriteKind::Fan, 1, vec![], "fan-max");
    }
    bx += 72.0;
    if c.chip("dash.fan.custom", bx, y + 10.0, 78.0, 32.0, "自定义", st.fan_mode == 2, Some(p.accent_green), Some(p.accent_text)) {
        st.fan_mode = 2; st.log("风扇：自定义曲线"); enqueue(worker, WriteKind::Fan, 6, vec![], "fan-custom");
    }
    c.text("dash.fan.health", x + 62.0, y + 50.0, 160.0, 18.0, "曲线正常", 11.0, p.good, false, Align2::LEFT_CENTER);
    for i in 0..4 {
        let bh = 4.0 + i as f32 * 3.0;
        c.ui.painter().rect_filled(c.r(x + 220.0 + i as f32 * 12.0, y + 64.0 - bh, 10.0, bh), 2.0, p.accent_green);
    }
    c.line(Pos2::new(x + 12.0, y + 80.0), Pos2::new(x + w - 12.0, y + 80.0), p.border, 0.8);

    c.text("dash.plan.label", x + 12.0, y + 96.0, 80.0, 22.0, "电源与显示", 12.0, p.text, false, Align2::LEFT_CENTER);
    let mut px = x + 96.0;
    for (id, label, mode) in [("dash.plan.0", "节能", 0), ("dash.plan.1", "平衡", 1), ("dash.plan.2", "高性能", 2)] {
        if c.chip(id, px, y + 88.0, 62.0, 30.0, label, st.power_plan == mode, None, None) {
            st.power_plan = mode; st.log(format!("电源计划：{}", label));
            enqueue(worker, WriteKind::PowerPlan, mode, vec![], label);
        }
        px += 72.0;
    }
    c.text("dash.refresh", x + 12.0, y + 130.0, w - 24.0, 24.0,
        &format!("刷新率 {} Hz  ·  2560×1440", st.refresh_hz), 11.0, p.text, false, Align2::LEFT_CENTER);
}

fn power_profiles(c: &mut Canvas, st: &mut MainState, worker: Option<&Arc<Worker>>) {
    let (x, y, w, h) = (RIGHT_X, TOP_Y, RIGHT_W, 112.0);
    let p = c.pal;
    c.panel(x, y, w, h, None);
    c.text("dash.profile.title", x + 12.0, y + 8.0, 180.0, 18.0, "性能释放模式", 12.0, p.text, false, Align2::LEFT_CENTER);
    c.text("dash.profile.en", x + w - 132.0, y + 8.0, 120.0, 18.0, "Power Profiles", 10.0, p.muted, false, Align2::RIGHT_CENTER);
    let profiles = [
        ("dash.profile.1", "省电", "续航优先", 1),
        ("dash.profile.0", "安静", "低噪音 · ~30W", 0),
        ("dash.profile.3", "均衡", "性能·温度平衡", 3),
        ("dash.profile.2", "性能", "满血释放", 2),
    ];
    let gap = 12.0;
    let cw = (w - 24.0 - gap * 3.0) / 4.0; // ~110
    for (i, (id, title, sub, mode)) in profiles.iter().enumerate() {
        let cx = x + 12.0 + i as f32 * (cw + gap);
        let active = st.power_mode == *mode;
        let r = c.r(cx, y + 30.0, cw, 70.0);
        c.ui.painter().rect_filled(r, 8.0, if active { p.accent } else { p.card_alt });
        c.ui.painter().rect_stroke(r, 8.0, egui::Stroke::new(if active { 1.5_f32 } else { 1.0_f32 },
            if active { p.accent } else { p.border }), egui::StrokeKind::Inside);
        if active {
            c.ui.painter().rect_filled(c.r(cx + 14.0, y + 96.0, cw - 28.0, 2.5), 1.0, p.accent_soft);
        }
        let tc = if active { p.accent_text } else { p.text };
        let sc = if active { p.accent_text } else { p.muted };
        c.circle(Pos2::new(cx + cw * 0.5, y + 41.0), 3.0,
            if active { p.accent_text } else { p.border }, None);
        c.text(&format!("{}.title", id), cx + 4.0, y + 48.0, cw - 8.0, 20.0,
            title, 14.0, tc, false, Align2::CENTER_CENTER);
        c.text(&format!("{}.sub", id), cx + 4.0, y + 72.0, cw - 8.0, 16.0,
            *sub, 10.0, sc, false, Align2::CENTER_CENTER);
        if c.ui.interact(r, c.ui.id().with(id), egui::Sense::click()).clicked() {
            st.power_mode = *mode;
            st.log(format!("性能释放模式：{}", title));
            enqueue(worker, WriteKind::Power, *mode, vec![], title);
        }
    }
}

fn scenes(c: &mut Canvas, st: &mut MainState, worker: Option<&Arc<Worker>>) {
    let p = c.pal;
    let (x, y) = (RIGHT_X, TOP_Y + 124.0);
    c.text("dash.scene.title", x, y + 4.0, 60.0, 24.0, "场景", 12.0, p.text, false, Align2::LEFT_CENTER);
    let mut sx = x + 60.0;
    for (id, label, v) in [("dash.scene.0", "游戏", 0), ("dash.scene.1", "安静", 1), ("dash.scene.2", "省电", 2)] {
        if c.chip(id, sx, y, 68.0, 30.0, label, st.scene == v, None, None) {
            st.scene = v; st.log(format!("场景「{}」：电源/风扇/键盘灯/亮度已按顺序提交", label));
            let (mode, fan, bright, led_mode) = match v {
                0 => (2, 1, 100, 2), 1 => (0, 0, 55, 1), _ => (1, 0, 40, 0),
            };
            st.power_mode = mode; st.fan_mode = fan; st.brightness = bright; st.led_mode = led_mode;
            enqueue(worker, WriteKind::Power, mode, vec![], "scene-power");
            enqueue(worker, WriteKind::Fan, fan, vec![], "scene-fan");
            enqueue(worker, WriteKind::Brightness, bright, vec![], "scene-brightness");
            enqueue(worker, WriteKind::Led, led_mode, st.led_reports(st.led_rgb), "scene-led");
        }
        sx += 80.0;
    }
    c.text("dash.scene.hint", x, y + 36.0, RIGHT_W, 18.0,
        "点一下同时改电源、风扇、键盘灯、亮度（自定义曲线不受影响）", 10.5, p.muted, false, Align2::LEFT_CENTER);
    c.text("dash.auto.title", x, y + 60.0, 80.0, 28.0, "自动切换", 12.0, p.text, false, Align2::LEFT_CENTER);
    if c.chip("dash.auto.off", x + 86.0, y + 56.0, 56.0, 32.0, "关", !st.auto_switch, None, None) { st.auto_switch = false; st.log("自动切换：关"); }
    if c.chip("dash.auto.on", x + 154.0, y + 56.0, 56.0, 32.0, "开", st.auto_switch, None, None) { st.auto_switch = true; st.log("自动切换：开"); }
    c.text("dash.auto.hint", x + 270.0, y + 60.0, RIGHT_W - 272.0, 24.0, "插电/电池时自动套用", 10.5, p.muted, false, Align2::LEFT_CENTER);
}

fn segment_tabs(c: &mut Canvas, st: &mut MainState) {
    let x = BOT_RIGHT_X + 12.0;
    let y = BOT_Y + 10.0;
    for (i, (id, label)) in ["dash.seg.0", "dash.seg.1", "dash.seg.2"].iter()
        .zip(["风扇曲线", "显卡模式", "存储与亮度"].iter()).enumerate() {
        if c.chip(id, x + i as f32 * 120.0, y, 108.0, 30.0, label, st.dash_seg == i, None, None) {
            st.dash_seg = i;
        }
    }
}

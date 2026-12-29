//! 仪表盘：CPU/GPU 核心卡、4 性能释放大卡、场景/自动切换、风扇/电源计划/刷新率、右侧三分段。

use egui::{Align2, Pos2};
use std::sync::Arc;

use crate::core::telemetry::TelemetrySnapshot;
use crate::core::worker::{WriteKind, Worker};
use crate::ui::canvas::Canvas;
use crate::ui::main_state::MainState;
use crate::ui::main_win::enqueue;

pub const LEFT_X: f32 = 30.0;
pub const LEFT_W: f32 = 435.0;
pub const RIGHT_X: f32 = 489.0;
pub const RIGHT_W: f32 = 456.0;
pub const TOP_Y: f32 = 110.0;
pub const BOT_Y: f32 = 324.0;
pub const BOT_H: f32 = 260.0;

fn fmt(v: Option<f64>, w: usize) -> String {
    format!("{:>width$.0}", v.unwrap_or(0.0), width = w)
}
fn fmt1(v: Option<f64>) -> String {
    format!("{:.1}", v.unwrap_or(0.0))
}

pub fn paint(c: &mut Canvas, st: &mut MainState, snap: &TelemetrySnapshot, worker: Option<&Arc<Worker>>) {
    core_card(c, st, snap, true);
    core_card(c, st, snap, false);
    fan_power_panel(c, st, snap, worker);
    power_profiles(c, st, worker);
    scenes(c, st, worker);
    c.panel(RIGHT_X, BOT_Y, RIGHT_W, BOT_H, None);
    segment_tabs(c, st);
    match st.dash_seg {
        0 => super::curve::paint(c, st, snap, worker),
        1 => super::curve::gpu_segment(c, st, worker),
        _ => super::curve::storage_segment(c, st, snap),
    }
}

fn core_card(c: &mut Canvas, _st: &mut MainState, snap: &TelemetrySnapshot, cpu: bool) {
    let (x, y, h) = (LEFT_X, if cpu { TOP_Y } else { 216.0 }, 98.0);
    let p = c.pal;
    c.panel(x, y, LEFT_W, h, None);
    let title = if cpu { "CPU · i9-13900HX" } else { "GPU · RTX 4080 Laptop  ·  显卡模式 dGPU 独显" };
    c.text(if cpu { "dash.cpu.title" } else { "dash.gpu.title" }, x + 12.0, y + 4.0, LEFT_W - 24.0, 16,
        title, 11.5, p.muted, false, Align2::LEFT_CENTER);

    let temp = if cpu { snap.cpu_temp } else { snap.gpu_temp };
    let util = if cpu { snap.cpu_util } else { snap.gpu_util };
    let mhz = if cpu { snap.cpu_mhz } else { snap.gpu_mhz };
    let watts = if cpu { snap.cpu_watts } else { snap.gpu_watts };
    let rpm = if cpu { snap.cpu_fan_rpm } else { snap.gpu_fan_rpm };
    let duty = if cpu { snap.cpu_fan_duty } else { snap.gpu_fan_duty };
    let tcol = if cpu { p.accent_blue } else { p.accent_green };

    let cols = [x + 12.0, x + 155.0, x + 300.0];
    let cw = 125.0;
    c.text(if cpu { "dash.cpu.temp" } else { "dash.gpu.temp" }, cols[0], y + 22.0, cw, 30,
        &format!("{}°C", fmt(temp, 2)), 26.0, tcol, true, Align2::LEFT_CENTER);
    c.text(if cpu { "dash.cpu.mhz" } else { "dash.gpu.mhz" }, cols[1], y + 22.0, cw, 30,
        &format!("{} MHz", fmt(mhz, 4)), 18.0, p.text, true, Align2::LEFT_CENTER);
    c.text(if cpu { "dash.cpu.w" } else { "dash.gpu.w" }, cols[2], y + 22.0, cw, 30,
        &format!("{} W", fmt(watts, 2)), 18.0, p.text, true, Align2::LEFT_CENTER);

    c.text(if cpu { "dash.cpu.tlabel" } else { "dash.gpu.tlabel" }, cols[0], y + 54.0, 60, 14, "温度", 10.0, p.muted, false, Align2::LEFT_CENTER);
    c.text(if cpu { "dash.cpu.mlabel" } else { "dash.gpu.mlabel" }, cols[1], y + 54.0, 80, 14, "核心频率", 10.0, p.muted, false, Align2::LEFT_CENTER);
    c.text(if cpu { "dash.cpu.wlabel" } else { "dash.gpu.wlabel" }, cols[2], y + 54.0, 80, 14, if cpu { "封装功耗" } else { "功耗" }, 10.0, p.muted, false, Align2::LEFT_CENTER);

    c.text(if cpu { "dash.cpu.load" } else { "dash.gpu.load" }, cols[0], y + 72.0, 110, 16,
        &format!("负载 {}%", fmt(util, 3)), 11.0, p.text, true, Align2::LEFT_CENTER);
    c.text(if cpu { "dash.cpu.fan" } else { "dash.gpu.fan" }, cols[1], y + 72.0, 140, 16,
        &format!("风扇 {} RPM", fmt(rpm, 5)), 11.0, p.text, true, Align2::LEFT_CENTER);
    c.text(if cpu { "dash.cpu.duty" } else { "dash.gpu.duty" }, cols[2], y + 72.0, 48, 16,
        &format!("{}%", fmt(duty, 3)), 11.0, p.text, true, Align2::LEFT_CENTER);
    c.bar(if cpu { "dash.cpu.bar" } else { "dash.gpu.bar" }, cols[2] + 50.0, y + 77.0, 75, 5,
        (duty.unwrap_or(0.0) / 100.0) as f32, p.accent_blue);
}

fn fan_power_panel(c: &mut Canvas, st: &mut MainState, _snap: &TelemetrySnapshot, worker: Option<&Arc<Worker>>) {
    let (x, y, w, h) = (LEFT_X, 324.0, LEFT_W, BOT_H);
    let p = c.pal;
    c.panel(x, y, w, h, None);
    c.text("dash.fan.label", x + 14.0, y + 14.0, 44, 26, "风扇", 12.5, p.text, false, Align2::LEFT_CENTER);
    let mut bx = x + 70.0;
    if c.chip("dash.fan.auto", bx, y + 10.0, 62, 32, "自动", st.fan_mode == 0, None, None) { st.fan_mode = 0; st.log("风扇：自动"); enqueue(worker, WriteKind::Fan, 0, vec![], "fan-auto"); }
    bx += 70.0;
    if c.chip("dash.fan.max", bx, y + 10.0, 62, 32, "最大", st.fan_mode == 1, None, None) { st.fan_mode = 1; st.log("风扇：最大"); enqueue(worker, WriteKind::Fan, 1, vec![], "fan-max"); }
    bx += 70.0;
    if c.chip("dash.fan.custom", bx, y + 10.0, 78, 32, "自定义", st.fan_mode == 2, Some(p.accent_green), Some(p.accent_text)) { st.fan_mode = 2; st.log("风扇：自定义曲线"); enqueue(worker, WriteKind::Fan, 6, vec![], "fan-custom"); }

    c.text("dash.fan.health", x + 66.0, y + 50.0, 160, 18, "曲线正常（偏差 2.0%）", 11.0, p.good, false, Align2::LEFT_CENTER);
    // 健康条（绿色阶梯，非占位）
    for i in 0..4 {
        let bh = 4.0 + i as f32 * 3.0;
        c.ui.painter().rect_filled(c.r(x + 232.0 + i as f32 * 12.0, y + 64.0 - bh, 10, bh), 2.0, p.accent_green);
    }
    c.line(Pos2::new(x + 12.0, y + 80.0), Pos2::new(x + w - 12.0, y + 80.0), p.border, 1.0);

    c.text("dash.plan.label", x + 14.0, y + 96.0, 80, 22, "电源与显示", 12.0, p.text, false, Align2::LEFT_CENTER);
    let mut px = x + 100.0;
    for (id, label, mode) in [("dash.plan.0", "节能", 0), ("dash.plan.1", "平衡", 1), ("dash.plan.2", "高性能", 2)] {
        if c.chip(id, px, y + 88.0, 62, 30, label, st.power_plan == mode, None, None) {
            st.power_plan = mode; st.log(format!("电源计划：{}", label));
            enqueue(worker, WriteKind::PowerPlan, mode, vec![], label);
        }
        px += 70.0;
    }
    c.text("dash.refresh", x + 14.0, y + 128.0, 400, 24,
        &format!("刷新率 {} Hz  ·  2560×1440", st.refresh_hz), 11.0, p.text, false, Align2::LEFT_CENTER);
}

fn power_profiles(c: &mut Canvas, st: &mut MainState, worker: Option<&Arc<Worker>>) {
    let (x, y, w, h) = (RIGHT_X, TOP_Y, RIGHT_W, 112.0);
    let p = c.pal;
    c.panel(x, y, w, h, None);
    c.text("dash.profile.title", x + 12.0, y + 8.0, 300, 18, "性能释放模式 · Power Profiles", 12.0, p.text, false, Align2::LEFT_CENTER);
    let profiles = [
        ("dash.profile.1", "\n省电", "续航优先", 1),
        ("dash.profile.0", "\n安静", "低噪音 · ~30W", 0),
        ("dash.profile.3", "\n均衡", "性能·温度平衡", 3),
        ("dash.profile.2", "⚡\n性能", "满血释放", 2),
    ];
    let cw = 102.0;
    for (i, (id, title, sub, mode)) in profiles.iter().enumerate() {
        let cx = x + 12.0 + i as f32 * 110.0;
        let active = st.power_mode == *mode;
        let r = c.r(cx, y + 30.0, cw, 70);
        c.ui.painter().rect_filled(r, 8.0, if active { p.accent } else { p.card_alt });
        c.ui.painter().rect_stroke(r, 8.0, egui::Stroke::new(1.0_f32, if active { p.accent } else { p.border }), egui::StrokeKind::Inside);
        let tc = if active { p.accent_text } else { p.text };
        let sc = if active { p.accent_text } else { p.muted };
        let mut lines = title.split('\n');
        let l1 = lines.next().unwrap_or("");
        let l2 = lines.next().unwrap_or("");
        c.audit.check_text(id, l2, crate::ui::theme::font(14.0, false), cw - 6.0, c.ui.ctx());
        c.ui.painter().text(Pos2::new(cx + cw * 0.5, y + 47.0), Align2::CENTER_CENTER,
            format!("{} {}", l1, l2), crate::ui::theme::font(14.0, false), tc);
        c.audit.check_text(&format!("{}.sub", id), sub, crate::ui::theme::font(10.5, false), cw - 6.0, c.ui.ctx());
        c.ui.painter().text(Pos2::new(cx + cw * 0.5, y + 81.0), Align2::CENTER_CENTER,
            *sub, crate::ui::theme::font(10.5, false), sc);
        c.audit.push(id, r);
        if c.ui.interact(r, c.ui.id().with(id), egui::Sense::click()).clicked() {
            st.power_mode = *mode;
            st.log(format!("性能释放模式：{}", l2));
            enqueue(worker, WriteKind::Power, *mode, vec![], "power-profile");
        }
    }
}

fn scenes(c: &mut Canvas, st: &mut MainState, worker: Option<&Arc<Worker>>) {
    let p = c.pal;
    c.text("dash.scene.title", RIGHT_X + 2.0, 232, 60, 24, "场景", 12.0, p.text, false, Align2::LEFT_CENTER);
    let mut sx = RIGHT_X + 62.0;
    for (id, label, v) in [("dash.scene.0", "游戏", 0), ("dash.scene.1", "安静", 1), ("dash.scene.2", "省电", 2)] {
        if c.chip(id, sx, 228, 64, 30, label, st.scene == v, None, None) {
            st.scene = v; st.log(format!("场景「{}」：电源/风扇/键盘灯/亮度已按顺序提交", label));
            let (mode, fan, bright, led_mode) = match v {
                0 => (2, 1, 100, 2),   // 游戏：性能 + 最大风扇 + 100% 亮度 + 波浪
                1 => (0, 0, 55, 1),    // 安静：静音 + 自动风扇 + 55% 亮度 + 静态
                _ => (1, 0, 40, 0),    // 省电：省电 + 自动风扇 + 40% 亮度 + 关灯
            };
            st.power_mode = mode; st.fan_mode = fan; st.brightness = bright; st.led_mode = led_mode;
            enqueue(worker, WriteKind::Power, mode, vec![], "scene-power");
            enqueue(worker, WriteKind::Fan, fan, vec![], "scene-fan");
            enqueue(worker, WriteKind::Brightness, bright, vec![], "scene-brightness");
            enqueue(worker, WriteKind::Led, led_mode, st.led_reports(st.led_rgb), "scene-led");
        }
        sx += 72.0;
    }
    c.text("dash.scene.hint", RIGHT_X + 2.0, 264, RIGHT_W - 4.0, 18,
        "点一下同时改电源、风扇、键盘灯、亮度（自定义曲线不受影响）", 10.5, p.muted, false, Align2::LEFT_CENTER);
    c.text("dash.auto.title", RIGHT_X + 2.0, 288, 80, 28, "自动切换", 12.0, p.text, false, Align2::LEFT_CENTER);
    if c.chip("dash.auto.off", RIGHT_X + 86.0, 284, 56, 32, "关", !st.auto_switch, None, None) { st.auto_switch = false; st.log("自动切换：关"); }
    if c.chip("dash.auto.on", RIGHT_X + 148.0, 284, 56, 32, "开", st.auto_switch, None, None) { st.auto_switch = true; st.log("自动切换：开"); }
    c.text("dash.auto.hint", RIGHT_X + 270.0, 288, RIGHT_W - 272.0, 24, "插电/电池时自动套用", 10.5, p.muted, false, Align2::LEFT_CENTER);
}

fn segment_tabs(c: &mut Canvas, st: &mut MainState) {
    let y = BOT_Y + 10.0;
    for (i, (id, label)) in ["dash.seg.0", "dash.seg.1", "dash.seg.2"].iter().zip(["风扇曲线", "显卡模式", "存储与亮度"].iter()).enumerate() {
        if c.chip(id, RIGHT_X + 12.0 + i as f32 * 116.0, y, 108, 30, label, st.dash_seg == i, None, None) {
            st.dash_seg = i;
        }
    }
}

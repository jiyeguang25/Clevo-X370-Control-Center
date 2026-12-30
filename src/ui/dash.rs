//! 仪表盘 v2.0（减负）：16px 内边距 / 12px 间距 / 上 1:1.15 / 下 0.95:1.25。
//! 左侧集中性能选项（风扇、电源计划、场景）+ 内存/存储/亮度；右侧仅性能释放卡与曲线/显卡分段。

use egui::{Align2, Pos2, Sense};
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
pub const BOT_LEFT_X: f32 = LEFT_X;
pub const BOT_LEFT_W: f32 = LEFT_W;
pub const BOT_RIGHT_X: f32 = RIGHT_X;
pub const BOT_RIGHT_W: f32 = RIGHT_W;
pub const TOP_Y: f32 = 104.0;
pub const BOT_Y: f32 = 324.0;
pub const BOT_H: f32 = 260.0;

pub fn paint(c: &mut Canvas, st: &mut MainState, snap: &TelemetrySnapshot, worker: Option<&Arc<Worker>>) {
    core_card(c, st, snap, true);
    core_card(c, st, snap, false);
    power_profiles(c, st, worker);
    left_perf_panel(c, st, snap, worker);
    c.panel(BOT_RIGHT_X, BOT_Y, BOT_RIGHT_W, BOT_H, None);
    segment_tabs(c, st);
    match st.dash_seg {
        0 => super::curve::paint(c, st, snap, worker),
        _ => super::curve::gpu_segment(c, st, worker),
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
        &temp.map(|v| format!("{}°C", v.round() as i32)).unwrap_or_else(|| "--°C".into()), 24.0, tcol, true, Align2::LEFT_CENTER);
    c.text(&format!("dash.{}.tlabel", tag), cols[0], y + 55.0, 60.0, 13.0, "温度", 10.0, p.muted, false, Align2::LEFT_CENTER);
    c.bar(&format!("dash.{}.tbar", tag), cols[0], y + 69.0, 112.0, 3.0, (temp.unwrap_or(0.0) / 100.0) as f32, tcol);

    c.text(&format!("dash.{}.mhz", tag), cols[1], y + 27.0, 125.0, 28.0,
        &mhz.map(|v| format!("{:.2} GHz", v / 1000.0)).unwrap_or_else(|| "-- GHz".into()), 19.0, p.text, true, Align2::LEFT_CENTER);
    c.text(&format!("dash.{}.mlabel", tag), cols[1], y + 55.0, 80.0, 13.0, "有效频率", 10.0, p.muted, false, Align2::LEFT_CENTER);

    c.text(&format!("dash.{}.w", tag), cols[2], y + 27.0, 125.0, 28.0,
        &watts.map(|v| format!("{:.1} W", v)).unwrap_or_else(|| "-- W".into()), 19.0, p.text, true, Align2::LEFT_CENTER);
    c.text(&format!("dash.{}.wlabel", tag), cols[2], y + 55.0, 80.0, 13.0,
        if cpu { "封装功耗" } else { "显卡功耗" }, 10.0, p.muted, false, Align2::LEFT_CENTER);

    let by = y + 77.0;
    c.text(&format!("dash.{}.load", tag), x + 12.0, by, 92.0, 15.0,
        &util.map(|v| format!("负载 {}%", v.round() as i32)).unwrap_or_else(|| "负载 --%".into()), 10.5, p.text, true, Align2::LEFT_CENTER);
    c.bar(&format!("dash.{}.ubar", tag), x + 108.0, by + 5.0, 38.0, 5.0, (util.unwrap_or(0.0) / 100.0) as f32, tcol);
    c.text(&format!("dash.{}.fan", tag), x + 158.0, by, 142.0, 15.0,
        &rpm.map(|v| format!("风扇 {} RPM", v.round() as i32)).unwrap_or_else(|| "风扇 -- RPM".into()), 10.5, p.text, true, Align2::LEFT_CENTER);
    c.text(&format!("dash.{}.duty", tag), x + 330.0, by, 80.0, 15.0,
        &duty.map(|v| format!("占空比 {}%", v.round() as i32)).unwrap_or_else(|| "占空比 --%".into()), 10.5, p.muted, true, Align2::RIGHT_CENTER);
}

fn power_profiles(c: &mut Canvas, st: &mut MainState, worker: Option<&Arc<Worker>>) {
    let (x, y, w) = (RIGHT_X, TOP_Y, RIGHT_W);
    let p = c.pal;
    c.panel(x, y, w, 208.0, None);
    c.text("dash.profile.title", x + 12.0, y + 10.0, 200.0, 20.0, "性能释放模式", 13.0, p.text, false, Align2::LEFT_CENTER);
    c.text("dash.profile.en", x + w - 132.0, y + 10.0, 120.0, 20.0, "Power Profiles", 10.0, p.muted, false, Align2::RIGHT_CENTER);
    let profiles = [
        ("dash.profile.1", "省电", "续航优先", 1),
        ("dash.profile.0", "安静", "低噪音 · ~30W", 0),
        ("dash.profile.3", "均衡", "性能·温度平衡", 3),
        ("dash.profile.2", "性能", "满血释放", 2),
    ];
    let gap = 12.0;
    let cw = (w - 24.0 - gap * 3.0) / 4.0;
    for (i, (id, title, sub, mode)) in profiles.iter().enumerate() {
        let cx = x + 12.0 + i as f32 * (cw + gap);
        let active = st.power_mode == *mode;
        let r = c.r(cx, y + 44.0, cw, 116.0);
        c.ui.painter().rect_filled(r, 9.0, if active { p.accent } else { p.card_alt });
        c.ui.painter().rect_stroke(r, 9.0, egui::Stroke::new(if active { 1.5_f32 } else { 1.0_f32 },
            if active { p.accent } else { p.border }), egui::StrokeKind::Inside);
        if active {
            c.ui.painter().rect_filled(c.r(cx + 16.0, y + 154.0, cw - 32.0, 3.0), 1.5, p.accent_soft);
        }
        let tc = if active { p.accent_text } else { p.text };
        let sc = if active { p.accent_text } else { p.muted };
        c.circle(Pos2::new(cx + cw * 0.5, y + 64.0), 4.0, if active { p.accent_text } else { p.border }, None);
        c.text(&format!("{}.title", id), cx + 4.0, y + 92.0, cw - 8.0, 24.0, title, 16.0, tc, false, Align2::CENTER_CENTER);
        c.text(&format!("{}.sub", id), cx + 4.0, y + 128.0, cw - 8.0, 18.0, *sub, 10.5, sc, false, Align2::CENTER_CENTER);
        if c.ui.interact(r, c.ui.id().with(id), egui::Sense::click()).clicked() {
            st.power_mode = *mode;
            st.power_edit_at = Some(std::time::Instant::now());
            st.log(format!("性能释放模式：{}", title));
            enqueue(worker, WriteKind::Power, *mode, vec![], title);
        }
    }
    c.line(Pos2::new(x + 12.0, y + 176.0), Pos2::new(x + w - 12.0, y + 176.0), p.border, 0.8);
    c.text("dash.auto.title", x + 12.0, y + 186.0, 80.0, 22.0, "插电自动切换", 11.5, p.text, false, Align2::LEFT_CENTER);
    if c.chip("dash.auto.off", x + 108.0, y + 181.0, 56.0, 28.0, "关", !st.auto_switch, None, None) { st.auto_switch = false; st.log("插电自动切换：关"); }
    if c.chip("dash.auto.on", x + 172.0, y + 181.0, 56.0, 28.0, "开", st.auto_switch, None, None) { st.auto_switch = true; st.log("插电自动切换：开（插电→性能 / 拔电→省电，设置已保存）"); }
    c.text("dash.auto.hint", x + 246.0, y + 186.0, w - 258.0, 22.0, "插电/电池时自动套用性能配置", 10.0, p.muted, false, Align2::LEFT_CENTER);
}

/// 左侧下半：风扇 / 电源计划 / 场景 / 内存·存储·亮度
fn left_perf_panel(c: &mut Canvas, st: &mut MainState, snap: &TelemetrySnapshot, worker: Option<&Arc<Worker>>) {
    let (x, y, w) = (BOT_LEFT_X, BOT_Y, BOT_LEFT_W);
    let p = c.pal;
    c.panel(x, y, w, BOT_H, None);

    // 风扇模式
    c.text("dash.fan.label", x + 12.0, y + 8.0, 44.0, 26.0, "风扇", 12.0, p.text, false, Align2::LEFT_CENTER);
    let mut bx = x + 58.0;
    if c.chip("dash.fan.auto", bx, y + 6.0, 58.0, 28.0, "自动", st.fan_mode == 0, None, None) {
        st.fan_mode = 0; st.fan_edit_at = Some(std::time::Instant::now()); st.log("风扇：自动"); enqueue(worker, WriteKind::Fan, 0, vec![], "fan-auto");
    }
    bx += 66.0;
    if c.chip("dash.fan.max", bx, y + 6.0, 58.0, 28.0, "最大", st.fan_mode == 1, None, None) {
        st.fan_mode = 1; st.fan_edit_at = Some(std::time::Instant::now()); st.log("风扇：最大"); enqueue(worker, WriteKind::Fan, 1, vec![], "fan-max");
    }
    bx += 66.0;
    if c.chip("dash.fan.custom", bx, y + 6.0, 72.0, 28.0, "自定义", st.fan_mode == 2, Some(p.accent_green), Some(p.accent_text)) {
        st.fan_mode = 2; st.fan_edit_at = Some(std::time::Instant::now()); st.log("风扇：自定义曲线"); enqueue(worker, WriteKind::Fan, 6, vec![], "fan-custom");
    }
    let chealth = snap.curve_health.as_deref().unwrap_or("曲线正常");
    let ccol = if chealth.contains("正常") || chealth.eq_ignore_ascii_case("ok") { p.good } else { p.accent_orange };
    c.text_tip("dash.fan.health", x + 58.0, y + 40.0, 150.0, 16.0, chealth, 10.5, ccol,
        false, Align2::LEFT_CENTER, "来自 EC block 13 曲线表读回校验；若显示异常，请点「应用」重新写入或恢复 EC 自动");
    for i in 0..4 {
        let bh = 3.0 + i as f32 * 2.5;
        c.ui.painter().rect_filled(c.r(x + 210.0 + i as f32 * 10.0, y + 54.0 - bh, 8.0, bh), 2.0, p.accent_green);
    }
    c.line(Pos2::new(x + 12.0, y + 62.0), Pos2::new(x + w - 12.0, y + 62.0), p.border, 0.8);

    // 电源计划
    c.text("dash.plan.label", x + 12.0, y + 70.0, 76.0, 26.0, "电源计划", 11.5, p.text, false, Align2::LEFT_CENTER);
    let mut px = x + 94.0;
    for (id, label, mode) in [("dash.plan.0", "节能", 0), ("dash.plan.1", "平衡", 1), ("dash.plan.2", "高性能", 2)] {
        if c.chip(id, px, y + 69.0, 62.0, 28.0, label, st.power_plan == mode, None, None) {
            st.power_plan = mode; st.log(format!("电源计划：{}", label));
            enqueue(worker, WriteKind::PowerPlan, mode, vec![], label);
        }
        px += 70.0;
    }
    c.text("dash.refresh", x + 12.0, y + 102.0, w - 24.0, 18.0,
        &format!("刷新率 {} Hz  ·  2560×1440", st.refresh_hz), 10.0, p.muted, false, Align2::LEFT_CENTER);
    c.line(Pos2::new(x + 12.0, y + 126.0), Pos2::new(x + w - 12.0, y + 126.0), p.border, 0.8);

    // 场景（从右侧移入左侧，由性能选项区统一承载）
    c.text("dash.scene.title", x + 12.0, y + 134.0, 48.0, 26.0, "场景", 11.5, p.text, false, Align2::LEFT_CENTER);
    let mut sx = x + 64.0;
    for (id, label, v) in [("dash.scene.0", "游戏", 0), ("dash.scene.1", "安静", 1), ("dash.scene.2", "省电", 2)] {
        if c.chip(id, sx, y + 133.0, 64.0, 28.0, label, st.scene == v, None, None) {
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
        sx += 74.0;
    }
    c.text("dash.scene.hint", sx + 8.0, y + 134.0, w - (sx - x) - 20.0, 26.0,
        "一键联动", 9.5, p.muted, false, Align2::LEFT_CENTER);
    c.line(Pos2::new(x + 12.0, y + 168.0), Pos2::new(x + w - 12.0, y + 168.0), p.border, 0.8);

    // 内存 / 硬盘 / 亮度（原右侧「存储与亮度」搬入左侧）
    let used = (snap.total_ram_mb as f64 - snap.ram_free_mb as f64).max(0.0);
    let ram_pct = if snap.total_ram_mb > 0 { used / snap.total_ram_mb as f64 * 100.0 } else { 47.0 };
    c.text("dash.ram.label", x + 12.0, y + 174.0, 48.0, 22.0, "内存", 11.0, p.text, false, Align2::LEFT_CENTER);
    c.bar("dash.ram.bar", x + 64.0, y + 181.0, 110.0, 8.0, (ram_pct / 100.0) as f32, p.accent);
    c.text("dash.ram.text", x + 184.0, y + 174.0, 160.0, 22.0,
        &format!("已用 {:.1} / 31.8 GB", used / 1024.0), 10.5, p.text, false, Align2::LEFT_CENTER);
    c.text("dash.ram.pct", x + w - 52.0, y + 174.0, 40.0, 22.0,
        &format!("{}%", ram_pct.round() as i32), 11.0, p.accent_blue, true, Align2::RIGHT_CENTER);


    c.text("dash.disk.label", x + 12.0, y + 200.0, 48.0, 22.0, "存储", 11.0, p.text, false, Align2::LEFT_CENTER);
    c.text("dash.disk.name", x + 64.0, y + 200.0, w - 76.0, 22.0,
        "SAMSUNG MZVL21T0HCLR-00B00 954 GB", 9.5, p.muted, false, Align2::LEFT_CENTER);
    c.text("dash.disk.c", x + 12.0, y + 224.0, 76.0, 18.0, "C: Windows", 10.0, p.text, false, Align2::LEFT_CENTER);
    c.bar("dash.disk.bar", x + 92.0, y + 229.0, 110.0, 7.0, 506.0 / 952.0, p.accent_blue);
    c.text("dash.disk.size", x + 210.0, y + 224.0, 120.0, 18.0, "506 / 952 GB", 10.0, p.text, true, Align2::LEFT_CENTER);
    c.text("dash.disk.pct", x + w - 52.0, y + 224.0, 40.0, 18.0, "53%", 10.5, p.accent_blue, true, Align2::RIGHT_CENTER);

    c.text("dash.bright.label", x + 12.0, y + 246.0, 76.0, 22.0, "屏幕亮度", 11.0, p.text, false, Align2::LEFT_CENTER);
    let sx = x + 94.0;
    let sw = 230.0;
    c.ui.painter().rect_filled(c.r(sx, y + 251.0, sw, 7.0), 3.5, p.card_alt);
    c.ui.painter().rect_filled(c.r(sx, y + 251.0, sw * (st.brightness as f32 / 100.0), 7.0), 3.5, p.accent);
    let knob = sx + sw * (st.brightness as f32 / 100.0);
    c.ui.painter().rect_filled(c.r(knob - 4.0, y + 246.0, 8.0, 17.0), 2.0, p.accent_text);
    let hit = c.r(sx, y + 243.0, sw, 24.0);
    let drag = c.ui.interact(hit, c.ui.id().with("dash.bright.slider"), Sense::drag());
    drag.clone().on_hover_text("拖动调整屏幕亮度，松手后写入并读回校验（dxva2 / WMI 回退）");
    if drag.dragged() {
        if let Some(mx) = c.ui.input(|i| i.pointer.interact_pos()).map(|pt| pt.x) {
            st.brightness = (((mx - sx) / sw) * 100.0).clamp(0.0, 100.0) as i32;
        }
    }
    if drag.drag_stopped() {
        enqueue(worker, WriteKind::Brightness, st.brightness, vec![], "brightness-slider");
        st.log(format!("屏幕亮度 → {}%（读回校验）", st.brightness));
    }
    c.audit.push("dash.bright.slider", hit);
    c.text("dash.bright.pct", x + w - 52.0, y + 246.0, 40.0, 22.0,
        &format!("{}%", st.brightness), 11.0, p.text, true, Align2::RIGHT_CENTER);
}

fn segment_tabs(c: &mut Canvas, st: &mut MainState) {
    let x = BOT_RIGHT_X + 12.0;
    let y = BOT_Y + 10.0;
    for (i, (id, label)) in ["dash.seg.0", "dash.seg.1"].iter().zip(["风扇曲线", "显卡模式"].iter()).enumerate() {
        let r = c.r(x + i as f32 * 120.0, y, 108.0, 30.0);
        if c.chip(id, r.min.x, r.min.y, 108.0, 30.0, label, st.dash_seg == i, None, None) {
            st.dash_seg = i;
        }
        c.ui.interact(r, c.ui.id().with(format!("{}.tip", id)), egui::Sense::hover())
            .on_hover_text(if i == 0 {
                "查看并编辑 EC 真实 4 节点风扇曲线（仅节点 2/3 可调）"
            } else {
                "暂存 pre-boot 显卡模式（需重启生效，不会自动重启）"
            });
    }
}



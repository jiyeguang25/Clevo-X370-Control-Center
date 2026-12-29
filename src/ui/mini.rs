//! 托盘监控小窗（对齐 v6.1 06/07 截图）：横排 520×176 / 竖排 300×320。
//! 复用 Arc<Mutex<TelemetrySnapshot>>；竖排顶部强制两行；支持拖动位置、横竖切换、透明度、仅全屏隐藏。

use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, vec2};

use crate::core::telemetry::TelemetrySnapshot;
use crate::ui::audit::Audit;
use crate::ui::theme::{font, Palette};

pub const ROW_SIZE: [f32; 2] = [520.0, 176.0];
pub const COLUMN_SIZE: [f32; 2] = [300.0, 320.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniLayout { Row, Column }

impl MiniLayout {
    pub fn size(&self) -> [f32; 2] {
        match self { Self::Row => ROW_SIZE, Self::Column => COLUMN_SIZE }
    }
    pub fn label(&self) -> &'static str {
        match self { Self::Row => "横排", Self::Column => "竖排" }
    }
}

#[derive(Debug, Clone)]
pub struct MiniState {
    pub layout: MiniLayout,
    pub opacity_pct: i32,       // 100 / 75 / 50 / 30
    pub topmost: bool,
    pub fullscreen_only: bool,
    pub dark: bool,
    pub exit: bool,
    pub drag_requested: bool,
}

impl Default for MiniState {
    fn default() -> Self {
        Self {
            layout: MiniLayout::Row, opacity_pct: 100, topmost: true,
            fullscreen_only: false, dark: true, exit: false, drag_requested: false,
        }
    }
}

impl MiniState {
    pub fn cycle_opacity(&mut self) {
        self.opacity_pct = match self.opacity_pct {
            100 => 75, 75 => 50, 50 => 30, _ => 100,
        };
    }
    pub fn toggle_layout(&mut self) {
        self.layout = match self.layout {
            MiniLayout::Row => MiniLayout::Column,
            MiniLayout::Column => MiniLayout::Row,
        };
    }
}

pub struct MiniUiOutcome {
    pub exit_clicked: bool,
    pub drag_requested: bool,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), vec2(w, h))
}

fn draw_cell(
    ui: &mut egui::Ui, audit: &mut Audit, pal: &Palette,
    name: &str, r: Rect, title: Option<&str>, lines: &[(String, f32, bool, Color32)],
) {
    ui.painter().rect_filled(r, 6.0, pal.card);
    ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    audit.push(name, r);
    let mut top = r.min.y;
    if let Some(t) = title {
        let f = font(10.5, false);
        audit.check_text(&format!("{name}.title"), t, f.clone(), r.width() - 10.0, ui.ctx());
        ui.painter().text(Pos2::new(r.min.x + 6.0, top + 3.0), Align2::LEFT_TOP, t, f, pal.muted);
        top += 16.0;
    }
    let avail = r.max.y - top;
    let n = lines.len().max(1) as f32;
    let slot = (avail / n).min(30.0);
    let start = top + (avail - slot * n).max(0.0) * 0.5;
    for (i, (text, size, mono, color)) in lines.iter().enumerate() {
        let f = font(*size, *mono);
        audit.check_text(name, text, f.clone(), r.width() - 10.0, ui.ctx());
        ui.painter().text(
            Pos2::new(r.min.x + r.width() - 6.0, start + slot * (i as f32 + 0.5)),
            Align2::RIGHT_CENTER, text, f, *color,
        );
    }
}

fn draw_button(
    ui: &mut egui::Ui, audit: &mut Audit, pal: &Palette,
    name: &str, r: Rect, label: &str, active: bool,
) -> bool {
    let fill = if active { pal.accent_soft } else { pal.card_alt };
    let stroke_col = if active { pal.accent } else { pal.border };
    let resp = ui.allocate_rect(r, Sense::click());
    resp.clone().on_hover_text(label);
    ui.painter().rect_filled(r, 5.0, fill);
    ui.painter().rect_stroke(r, 5.0, Stroke::new(1.0_f32, stroke_col), egui::StrokeKind::Inside);
    let f = font(11.0, false);
    audit.check_text(name, label, f.clone(), r.width() - 4.0, ui.ctx());
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, f, if active { pal.accent } else { pal.text });
    audit.push(name, r);
    resp.clicked()
}

fn fmt_temp(v: Option<f64>) -> String { format!("{:>4.0} °C", v.unwrap_or(0.0)) }
fn fmt_pct(v: Option<f64>) -> String { format!("{:>3.0}%", v.unwrap_or(0.0)) }
fn fmt_watt(v: Option<f64>) -> String { format!("{}W", v.unwrap_or(0.0).round() as i32) }
fn fmt_rpm(v: Option<f64>) -> String { format!("{}RPM", v.unwrap_or(0.0).round() as i32) }

fn power_name(mode: i32) -> &'static str {
    match mode { 1 => "省电", 0 => "安静", 3 => "均衡", _ => "性能" }
}
fn fan_name(mode: i32) -> &'static str {
    match mode { 0 => "自动", 1 => "最大", 6 => "自定义", _ => "自动" }
}

fn title_bar(ui: &mut egui::Ui, audit: &mut Audit, pal: &Palette, r: Rect, out: &mut MiniUiOutcome) {
    let resp = ui.allocate_rect(r, Sense::click() | Sense::drag());
    resp.clone().on_hover_text("拖动调整小窗位置");
    if resp.drag_started() { out.drag_requested = true; }
    ui.painter().circle_filled(Pos2::new(r.min.x + 12.0, r.center().y), 4.0, pal.accent_blue);
    let f = font(12.0, false);
    audit.check_text("mini.title", "ClevoHelper · 性能监控", f.clone(), r.width() - 24.0, ui.ctx());
    ui.painter().text(Pos2::new(r.min.x + 22.0, r.center().y), Align2::LEFT_CENTER,
        "ClevoHelper · 性能监控", f, pal.text);
    audit.push("mini.title", r);
}

fn power_pills(ui: &mut egui::Ui, audit: &mut Audit, pal: &Palette, snap: &TelemetrySnapshot, y: f32, x0: f32, w: f32, gap: f32) {
    let bw = (w - gap * 3.0) / 4.0;
    for (i, (mode, label)) in [(1, "省电"), (0, "安静"), (3, "均衡"), (2, "性能")].iter().enumerate() {
        let active = snap.power_mode == *mode;
        let fill = if active { Some(pal.accent_orange) } else { None };
        let tc = if active { Some(pal.accent_text) } else { None };
        let _ = ui;
        // 通过独立绘制保持与 chip 一致的审计
        let r = rect(x0 + i as f32 * (bw + gap), y, bw, 24.0);
        let f = font(11.0, false);
        audit.check_text(&format!("mini.p{}", mode), label, f.clone(), bw - 4.0, ui.ctx());
        ui.painter().rect_filled(r, 5.0, fill.unwrap_or(pal.card_alt));
        ui.painter().rect_stroke(r, 5.0, Stroke::new(1.0_f32, fill.unwrap_or(pal.border)), egui::StrokeKind::Inside);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, f, tc.unwrap_or(pal.text));
        audit.push(&format!("mini.p{}", mode), r);
    }
}

pub fn paint(
    ctx: &egui::Context, state: &mut MiniState, snap: &TelemetrySnapshot,
    pal: &Palette, audit: &mut Audit,
) -> MiniUiOutcome {
    let mut outcome = MiniUiOutcome { exit_clicked: false, drag_requested: false };
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(pal.bg))
        .show(ctx, |ui| {
            if state.layout == MiniLayout::Row { paint_row(ui, state, snap, pal, audit, &mut outcome); }
            else { paint_column(ui, state, snap, pal, audit, &mut outcome); }
        });
    outcome
}

fn paint_row(
    ui: &mut egui::Ui, state: &mut MiniState, snap: &TelemetrySnapshot,
    pal: &Palette, audit: &mut Audit, out: &mut MiniUiOutcome,
) {
    title_bar(ui, audit, pal, rect(4.0, 4.0, 250.0, 24.0), out);
    if draw_button(ui, audit, pal, "mini.vert", rect(274.0, 4.0, 44.0, 24.0), "竖排", false) { state.toggle_layout(); }
    if draw_button(ui, audit, pal, "mini.top", rect(322.0, 4.0, 44.0, 24.0), "置顶", state.topmost) { state.topmost = !state.topmost; }
    if draw_button(ui, audit, pal, "mini.fs", rect(370.0, 4.0, 44.0, 24.0), "全屏", state.fullscreen_only) { state.fullscreen_only = !state.fullscreen_only; }
    if draw_button(ui, audit, pal, "mini.op", rect(418.0, 4.0, 48.0, 24.0), &format!("{}%", state.opacity_pct), state.opacity_pct != 100) { state.cycle_opacity(); }
    if draw_button(ui, audit, pal, "mini.close", rect(470.0, 4.0, 46.0, 24.0), "关闭", false) { out.exit_clicked = true; }

    for (cpu, x) in [(true, 4.0_f32), (false, 264.0_f32)] {
        let tag = if cpu { "cpu" } else { "gpu" };
        let name = if cpu { "CPU" } else { "GPU" };
        let col = if cpu { pal.accent_blue } else { pal.accent_green };
        let temp = if cpu { snap.cpu_temp } else { snap.gpu_temp };
        let util = if cpu { snap.cpu_util } else { snap.gpu_util };
        let mhz = if cpu { snap.cpu_mhz } else { snap.gpu_mhz };
        let watts = if cpu { snap.cpu_watts } else { snap.gpu_watts };
        let rpm = if cpu { snap.cpu_fan_rpm } else { snap.gpu_fan_rpm };
        draw_cell(ui, audit, pal, &format!("mini.{}.card", tag), rect(x, 32.0, 252.0, 92.0), Some(name), &[
            (format!("{}  {}", fmt_temp(temp), fmt_pct(util)), 20.0, true, col),
            (format!("{} · {} · {}", (mhz.unwrap_or(0.0) as i32), fmt_watt(watts), fmt_rpm(rpm)), 10.5, true, pal.muted),
        ]);
        ui.painter().rect_filled(rect(x + 10.0, 112.0, 232.0, 4.0), 2.0, pal.card_alt);
        ui.painter().rect_filled(rect(x + 10.0, 112.0, 232.0 * (temp.unwrap_or(0.0) / 100.0) as f32, 4.0), 2.0, col);
    }
    let used = (snap.total_ram_mb as f64 - snap.ram_free_mb as f64).max(0.0);
    let ram_pct = if snap.total_ram_mb > 0 { used / snap.total_ram_mb as f64 * 100.0 } else { 0.0 };
    c_text(ui, audit, "mini.ram", rect(4.0, 128.0, 264.0, 16.0),
        &format!("内存 {}% · 已用 {:.1}/{:.1} GB", ram_pct.round(), used / 1024.0, snap.total_ram_mb as f64 / 1024.0),
        10.0, pal.text, true, Align2::LEFT_CENTER);
    ui.painter().rect_filled(rect(272.0, 134.0, 80.0, 4.0), 2.0, pal.card_alt);
    ui.painter().rect_filled(rect(272.0, 134.0, 80.0 * (ram_pct / 100.0) as f32, 4.0), 2.0, pal.accent);
    c_text(ui, audit, "mini.status", rect(358.0, 128.0, 158.0, 16.0),
        &format!("电源 {} · 风扇 {} · 电量 {}%", power_name(snap.power_mode), fan_name(snap.fan_mode), snap.battery_percent.unwrap_or(0.0).round()),
        9.0, pal.muted, false, Align2::RIGHT_CENTER);
    power_pills(ui, audit, pal, snap, 148.0, 4.0, 512.0, 4.0);
}

fn paint_column(
    ui: &mut egui::Ui, state: &mut MiniState, snap: &TelemetrySnapshot,
    pal: &Palette, audit: &mut Audit, out: &mut MiniUiOutcome,
) {
    title_bar(ui, audit, pal, rect(4.0, 4.0, 246.0, 24.0), out);
    if draw_button(ui, audit, pal, "mini.close", rect(254.0, 4.0, 42.0, 24.0), "×", false) { out.exit_clicked = true; }
    if draw_button(ui, audit, pal, "mini.horiz", rect(4.0, 30.0, 68.0, 24.0), "横排", false) { state.toggle_layout(); }
    if draw_button(ui, audit, pal, "mini.top", rect(76.0, 30.0, 68.0, 24.0), "置顶", state.topmost) { state.topmost = !state.topmost; }
    if draw_button(ui, audit, pal, "mini.fs", rect(148.0, 30.0, 68.0, 24.0), "仅全屏", state.fullscreen_only) { state.fullscreen_only = !state.fullscreen_only; }
    if draw_button(ui, audit, pal, "mini.op", rect(220.0, 30.0, 76.0, 24.0), &format!("透明度{}%", state.opacity_pct), state.opacity_pct != 100) { state.cycle_opacity(); }

    for (cpu, y) in [(true, 58.0_f32), (false, 150.0_f32)] {
        let tag = if cpu { "cpu" } else { "gpu" };
        let name = if cpu { "CPU" } else { "GPU" };
        let col = if cpu { pal.accent_blue } else { pal.accent_green };
        let temp = if cpu { snap.cpu_temp } else { snap.gpu_temp };
        let util = if cpu { snap.cpu_util } else { snap.gpu_util };
        let mhz = if cpu { snap.cpu_mhz } else { snap.gpu_mhz };
        let watts = if cpu { snap.cpu_watts } else { snap.gpu_watts };
        let rpm = if cpu { snap.cpu_fan_rpm } else { snap.gpu_fan_rpm };
        draw_cell(ui, audit, pal, &format!("mini.c.{}.card", tag), rect(4.0, y, 292.0, 86.0), Some(name), &[
            (format!("{}  {}", fmt_temp(temp), fmt_pct(util)), 22.0, true, col),
            (format!("{}MHz · {} · {}", (mhz.unwrap_or(0.0) as i32), fmt_watt(watts), fmt_rpm(rpm)), 10.0, true, pal.muted),
        ]);
        ui.painter().rect_filled(rect(14.0, y + 76.0, 272.0, 4.0), 2.0, pal.card_alt);
        ui.painter().rect_filled(rect(14.0, y + 76.0, 272.0 * (temp.unwrap_or(0.0) / 100.0) as f32, 4.0), 2.0, col);
    }
    let used = (snap.total_ram_mb as f64 - snap.ram_free_mb as f64).max(0.0);
    let ram_pct = if snap.total_ram_mb > 0 { used / snap.total_ram_mb as f64 * 100.0 } else { 0.0 };
    c_text(ui, audit, "mini.c.ram", rect(4.0, 240.0, 292.0, 16.0),
        &format!("内存 {}% · 已用 {:.1}/{:.1} GB", ram_pct.round(), used / 1024.0, snap.total_ram_mb as f64 / 1024.0),
        10.0, pal.text, true, Align2::LEFT_CENTER);
    c_text(ui, audit, "mini.c.status", rect(4.0, 258.0, 292.0, 16.0),
        &format!("电源 {} · 风扇 {} · 电量 {}%", power_name(snap.power_mode), fan_name(snap.fan_mode), snap.battery_percent.unwrap_or(0.0).round()),
        10.0, pal.muted, false, Align2::LEFT_CENTER);
    power_pills(ui, audit, pal, snap, 280.0, 4.0, 292.0, 6.0);
}

fn c_text(ui: &mut egui::Ui, audit: &mut Audit, name: &str, r: Rect, s: &str, size: f32,
          color: Color32, mono: bool, align: Align2) {
    let f = font(size, mono);
    audit.check_text(name, s, f.clone(), r.width(), ui.ctx());
    ui.painter().text(Pos2::new(if align == Align2::RIGHT_CENTER { r.max.x } else { r.min.x }, r.center().y),
        align, s, f, color);
    audit.push(name, r);
}

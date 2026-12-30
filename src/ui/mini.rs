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
}

#[derive(Debug, Clone)]
pub struct MiniState {
    pub layout: MiniLayout,
    pub opacity_pct: i32,       // 100 / 75 / 50 / 30
    pub topmost: bool,
    pub fullscreen_only: bool,
    pub dark: bool,
    pub exit: bool,
}

impl Default for MiniState {
    fn default() -> Self {
        Self {
            layout: MiniLayout::Row, opacity_pct: 100, topmost: true,
            fullscreen_only: false, dark: true, exit: false,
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
    ui.painter().rect_filled(r, 8.0, pal.card);
    ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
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
    name: &str, r: Rect, label: &str, active: bool, tip: &str,
) -> bool {
    let fill = if active { pal.accent_soft } else { pal.card_alt };
    let stroke_col = if active { pal.accent } else { pal.border };
    let resp = ui.allocate_rect(r, Sense::click());
    resp.clone().on_hover_text(tip);
    ui.painter().rect_filled(r, 7.0, fill);
    ui.painter().rect_stroke(r, 7.0, Stroke::new(1.0_f32, stroke_col), egui::StrokeKind::Inside);
    let f = font(11.0, false);
    audit.check_text(name, label, f.clone(), r.width() - 4.0, ui.ctx());
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, f, if active { pal.accent } else { pal.text });
    audit.push(name, r);
    resp.clicked()
}

fn fmt_temp(v: Option<f64>) -> String { v.map(|x| format!("{:>4.0} °C", x)).unwrap_or_else(|| "  -- °C".into()) }
fn fmt_pct(v: Option<f64>) -> String { v.map(|x| format!("{:>3.0}%", x)).unwrap_or_else(|| " --%".into()) }
fn fmt_watt(v: Option<f64>) -> String { v.map(|x| format!("{}W", x.round() as i32)).unwrap_or_else(|| "--W".into()) }
fn fmt_rpm(v: Option<f64>) -> String { v.map(|x| format!("{}RPM", x.round() as i32)).unwrap_or_else(|| "--RPM".into()) }
fn fmt_mhz(v: Option<f64>) -> String { v.map(|x| format!("{}MHz", x.round() as i32)).unwrap_or_else(|| "--MHz".into()) }
fn fmt_batt(v: Option<f64>) -> String { v.map(|x| format!("{}%", x.round())).unwrap_or_else(|| "--%".into()) }

fn power_name(mode: i32) -> &'static str {
    match mode { 1 => "省电", 0 => "安静", 3 => "均衡", _ => "性能" }
}
fn fan_name(mode: i32) -> &'static str {
    match mode { 0 => "自动", 1 => "最大", 6 => "自定义", _ => "自动" }
}

fn title_bar(ui: &mut egui::Ui, audit: &mut Audit, pal: &Palette, r: Rect,
             snap: &TelemetrySnapshot, out: &mut MiniUiOutcome) {
    let resp = ui.allocate_rect(r, Sense::click() | Sense::drag());
    if resp.drag_started() { out.drag_requested = true; }
    let degraded = !snap.pdh_ok || !snap.nvml_ok || snap.err.is_some();
    resp.clone().on_hover_text(if degraded {
        "拖动调整小窗位置（位置自动保存）· 遥测源降级，缺失项显示 --"
    } else { "拖动调整小窗位置（位置自动保存）" });
    if resp.dragged() {
        ui.painter().rect_filled(r, 8.0, pal.accent_soft);
    }
    ui.painter().circle_filled(Pos2::new(r.min.x + 12.0, r.center().y), 4.0,
        if resp.dragged() { pal.accent }
        else if degraded { pal.accent_orange }
        else { pal.accent_blue });
    let f = font(12.0, false);
    audit.check_text("mini.title", "ClevoHelper · 性能监控", f.clone(), r.width() - 24.0, ui.ctx());
    ui.painter().text(Pos2::new(r.min.x + 22.0, r.center().y), Align2::LEFT_CENTER,
        "ClevoHelper · 性能监控", f, pal.text);
    audit.push("mini.title", r);
}

fn power_pills(ui: &mut egui::Ui, audit: &mut Audit, pal: &Palette, snap: &TelemetrySnapshot, y: f32, x0: f32, w: f32, gap: f32, h: f32) {
    let bw = (w - gap * 3.0) / 4.0;
    for (i, (mode, label)) in [(1, "省电"), (0, "安静"), (3, "均衡"), (2, "性能")].iter().enumerate() {
        let active = snap.power_mode == *mode;
        let fill = if active { Some(pal.accent_orange) } else { None };
        let tc = if active { Some(pal.accent_text) } else { None };
        let _ = ui;
        // 通过独立绘制保持与 chip 一致的审计
        let r = rect(x0 + i as f32 * (bw + gap), y, bw, h);
        let f = font(11.0, false);
        audit.check_text(&format!("mini.p{}", mode), label, f.clone(), bw - 4.0, ui.ctx());
        ui.painter().rect_filled(r, 5.0, fill.unwrap_or(pal.card_alt));
        ui.painter().rect_stroke(r, 7.0, Stroke::new(1.0_f32, fill.unwrap_or(pal.border)), egui::StrokeKind::Inside);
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
    title_bar(ui, audit, pal, rect(8.0, 8.0, 228.0, 24.0), snap, out);
    if draw_button(ui, audit, pal, "mini.vert", rect(246.0, 8.0, 44.0, 24.0), "竖排", false,
        "切换为竖排布局（自动保存）") { state.toggle_layout(); }
    if draw_button(ui, audit, pal, "mini.top", rect(300.0, 8.0, 44.0, 24.0), "置顶", state.topmost,
        "小窗始终置顶于其它窗口（自动保存）") { state.topmost = !state.topmost; }
    if draw_button(ui, audit, pal, "mini.fs", rect(354.0, 8.0, 44.0, 24.0), "仅全屏", state.fullscreen_only,
        "仅在全屏游戏时显示小窗（自动保存）") { state.fullscreen_only = !state.fullscreen_only; }
    if draw_button(ui, audit, pal, "mini.op", rect(408.0, 8.0, 48.0, 24.0), &format!("{}%", state.opacity_pct), state.opacity_pct != 100,
        "点击循环透明度 100% → 75% → 50% → 30%（自动保存）") { state.cycle_opacity(); }
    if draw_button(ui, audit, pal, "mini.close", rect(466.0, 8.0, 46.0, 24.0), "关闭", false,
        "关闭监控小窗，可双击托盘图标或菜单重新唤出") { out.exit_clicked = true; }

    for (cpu, x) in [(true, 8.0_f32), (false, 265.0_f32)] {
        let tag = if cpu { "cpu" } else { "gpu" };
        let name = if cpu { "CPU" } else { "GPU" };
        let col = if cpu { pal.accent_blue } else { pal.accent_green };
        let temp = if cpu { snap.cpu_temp } else { snap.gpu_temp };
        let util = if cpu { snap.cpu_util } else { snap.gpu_util };
        let mhz = if cpu { snap.cpu_mhz } else { snap.gpu_mhz };
        let watts = if cpu { snap.cpu_watts } else { snap.gpu_watts };
        let rpm = if cpu { snap.cpu_fan_rpm } else { snap.gpu_fan_rpm };
        draw_cell(ui, audit, pal, &format!("mini.{}.card", tag), rect(x, 38.0, 247.0, 88.0), Some(name), &[
            (format!("{}  {}", fmt_temp(temp), fmt_pct(util)), 20.0, true, col),
            (format!("{} · {} · {}", fmt_mhz(mhz), fmt_watt(watts), fmt_rpm(rpm)), 10.5, true, pal.muted),
        ]);
        ui.painter().rect_filled(rect(x + 10.0, 116.0, 227.0, 4.0), 2.0, pal.card_alt);
        ui.painter().rect_filled(rect(x + 10.0, 116.0, 227.0 * (temp.unwrap_or(0.0) / 100.0) as f32, 4.0), 2.0, col);
    }
    let used = (snap.total_ram_mb as f64 - snap.ram_free_mb as f64).max(0.0);
    let ram_pct = if snap.total_ram_mb > 0 { used / snap.total_ram_mb as f64 * 100.0 } else { 0.0 };
    c_text(ui, audit, "mini.ram", rect(8.0, 132.0, 270.0, 16.0),
        &format!("内存 {}% · 已用 {:.1}/{:.1} GB", ram_pct.round(), used / 1024.0, snap.total_ram_mb as f64 / 1024.0),
        10.0, pal.text, true, Align2::LEFT_CENTER);
    ui.painter().rect_filled(rect(282.0, 138.0, 70.0, 4.0), 2.0, pal.card_alt);
    ui.painter().rect_filled(rect(282.0, 138.0, 70.0 * (ram_pct / 100.0) as f32, 4.0), 2.0, pal.accent);
    c_text(ui, audit, "mini.status", rect(360.0, 132.0, 152.0, 16.0),
        &format!("{} · {} · {}", power_name(snap.power_mode), fan_name(snap.fan_mode), fmt_batt(snap.battery_percent)),
        9.0, pal.muted, false, Align2::RIGHT_CENTER);
    power_pills(ui, audit, pal, snap, 150.0, 8.0, 504.0, 10.0, 18.0);
}

fn paint_column(
    ui: &mut egui::Ui, state: &mut MiniState, snap: &TelemetrySnapshot,
    pal: &Palette, audit: &mut Audit, out: &mut MiniUiOutcome,
) {
    title_bar(ui, audit, pal, rect(8.0, 8.0, 228.0, 24.0), snap, out);
    if draw_button(ui, audit, pal, "mini.close", rect(250.0, 8.0, 42.0, 24.0), "×", false,
        "关闭监控小窗，可双击托盘图标或菜单重新唤出") { out.exit_clicked = true; }
    if draw_button(ui, audit, pal, "mini.horiz", rect(8.0, 38.0, 64.0, 24.0), "横排", false,
        "切换为横排布局（自动保存）") { state.toggle_layout(); }
    if draw_button(ui, audit, pal, "mini.top", rect(82.0, 38.0, 64.0, 24.0), "置顶", state.topmost,
        "小窗始终置顶于其它窗口（自动保存）") { state.topmost = !state.topmost; }
    if draw_button(ui, audit, pal, "mini.fs", rect(156.0, 38.0, 64.0, 24.0), "仅全屏", state.fullscreen_only,
        "仅在全屏游戏时显示小窗（自动保存）") { state.fullscreen_only = !state.fullscreen_only; }
    if draw_button(ui, audit, pal, "mini.op", rect(230.0, 38.0, 62.0, 24.0), &format!("{}%", state.opacity_pct), state.opacity_pct != 100,
        "点击循环透明度 100% → 75% → 50% → 30%（自动保存）") { state.cycle_opacity(); }

    for (cpu, y) in [(true, 68.0_f32), (false, 164.0_f32)] {
        let tag = if cpu { "cpu" } else { "gpu" };
        let name = if cpu { "CPU" } else { "GPU" };
        let col = if cpu { pal.accent_blue } else { pal.accent_green };
        let temp = if cpu { snap.cpu_temp } else { snap.gpu_temp };
        let util = if cpu { snap.cpu_util } else { snap.gpu_util };
        let mhz = if cpu { snap.cpu_mhz } else { snap.gpu_mhz };
        let watts = if cpu { snap.cpu_watts } else { snap.gpu_watts };
        let rpm = if cpu { snap.cpu_fan_rpm } else { snap.gpu_fan_rpm };
        draw_cell(ui, audit, pal, &format!("mini.c.{}.card", tag), rect(8.0, y, 284.0, 86.0), Some(name), &[
            (format!("{}  {}", fmt_temp(temp), fmt_pct(util)), 22.0, true, col),
            (format!("{} · {} · {}", fmt_mhz(mhz), fmt_watt(watts), fmt_rpm(rpm)), 10.0, true, pal.muted),
        ]);
        ui.painter().rect_filled(rect(18.0, y + 76.0, 264.0, 4.0), 2.0, pal.card_alt);
        ui.painter().rect_filled(rect(18.0, y + 76.0, 264.0 * (temp.unwrap_or(0.0) / 100.0) as f32, 4.0), 2.0, col);
    }
    let used = (snap.total_ram_mb as f64 - snap.ram_free_mb as f64).max(0.0);
    let ram_pct = if snap.total_ram_mb > 0 { used / snap.total_ram_mb as f64 * 100.0 } else { 0.0 };
    c_text(ui, audit, "mini.c.ram", rect(8.0, 256.0, 284.0, 16.0),
        &format!("内存 {}% · 已用 {:.1}/{:.1} GB", ram_pct.round(), used / 1024.0, snap.total_ram_mb as f64 / 1024.0),
        10.0, pal.text, true, Align2::LEFT_CENTER);
    c_text(ui, audit, "mini.c.status", rect(8.0, 274.0, 284.0, 16.0),
        &format!("{} · {} · {}", power_name(snap.power_mode), fan_name(snap.fan_mode), fmt_batt(snap.battery_percent)),
        10.0, pal.muted, false, Align2::LEFT_CENTER);
    power_pills(ui, audit, pal, snap, 292.0, 8.0, 284.0, 10.0, 20.0);
}

fn c_text(ui: &mut egui::Ui, audit: &mut Audit, name: &str, r: Rect, s: &str, size: f32,
          color: Color32, mono: bool, align: Align2) {
    let f = font(size, mono);
    audit.check_text(name, s, f.clone(), r.width(), ui.ctx());
    ui.painter().text(Pos2::new(if align == Align2::RIGHT_CENTER { r.max.x } else { r.min.x }, r.center().y),
        align, s, f, color);
    audit.push(name, r);
}

/// 小窗位置兜底：允许多显示器负坐标，仅拦截 NaN/Inf 与极端越界（>1.5 倍屏宽）
pub fn clamp_mini_pos(pos: [f32; 2], size: [f32; 2], screen: [f32; 2]) -> [f32; 2] {
    let min_x = -screen[0] * 0.5;
    let max_x = screen[0] * 1.5 - size[0];
    let max_y = (screen[1] - size[1] - 8.0).max(8.0);
    [
        if pos[0].is_finite() && pos[0] >= min_x && pos[0] <= max_x { pos[0] } else { 8.0 },
        if pos[1].is_finite() && pos[1] >= 8.0 && pos[1] <= max_y { pos[1] } else { 8.0 },
    ]
}

#[cfg(test)]
mod tests {
    use super::{fmt_batt, fmt_mhz, fmt_temp, MiniLayout, MiniState};

    #[test]
    fn clamp_mini_pos_allows_multi_monitor_and_rejects_extremes() {
        let s = [1920.0, 1080.0];
        assert_eq!(super::clamp_mini_pos([-800.0, 100.0], [520.0, 176.0], s), [-800.0, 100.0]);
        assert_eq!(super::clamp_mini_pos([-100.0, -50.0], [520.0, 176.0], s), [-100.0, 8.0]);
        assert_eq!(super::clamp_mini_pos([9999.0, 9999.0], [520.0, 176.0], s), [8.0, 8.0]);
        assert_eq!(super::clamp_mini_pos([f32::NAN, 100.0], [300.0, 320.0], s), [8.0, 100.0]);
    }

    #[test]
    fn layout_and_opacity_cycle() {
        let mut st = MiniState::default();
        assert_eq!(st.layout, MiniLayout::Row);
        st.toggle_layout();
        assert_eq!(st.layout, MiniLayout::Column);
        st.toggle_layout();
        assert_eq!(st.layout, MiniLayout::Row);
        assert_eq!(st.opacity_pct, 100);
        st.cycle_opacity(); st.cycle_opacity(); st.cycle_opacity();
        assert_eq!(st.opacity_pct, 30);
        st.cycle_opacity();
        assert_eq!(st.opacity_pct, 100);
    }

    #[test]
    fn power_and_fan_names_cover_ec_modes() {
        assert_eq!(super::power_name(1), "省电");
        assert_eq!(super::power_name(0), "安静");
        assert_eq!(super::power_name(3), "均衡");
        assert_eq!(super::power_name(2), "性能");
        assert_eq!(super::power_name(99), "性能");
        assert_eq!(super::fan_name(0), "自动");
        assert_eq!(super::fan_name(1), "最大");
        assert_eq!(super::fan_name(6), "自定义");
        assert_eq!(super::fan_name(99), "自动");
    }

    #[test]
    fn missing_telemetry_formats_as_dashes() {
        assert_eq!(fmt_temp(None), "  -- °C");
        assert_eq!(fmt_mhz(None), "--MHz");
        assert_eq!(fmt_batt(None), "--%");
        assert_eq!(fmt_batt(Some(76.4)), "76%");
    }
}





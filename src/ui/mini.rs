//! 托盘监控小窗（对齐 v6.1 06/07 截图）：横排 520×176 / 竖排 300×320。
//! 复用 Arc<Mutex<TelemetrySnapshot>>；竖排顶部强制两行；支持拖动位置、横竖切换、透明度、仅全屏隐藏。

use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, vec2};

use crate::core::telemetry::TelemetrySnapshot;
use crate::ui::audit::Audit;
use crate::ui::theme::{font, Palette, FS_CAPTION, FS_NUM};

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
    pub power_clicked: Option<i32>,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), vec2(w, h))
}

/// CPU/GPU 固定三行紧凑卡片：
/// 1) 小号 muted 标题（左侧色点 + CPU/GPU）
/// 2) 小号弱化标签 + 22px 等宽大数值（定宽右对齐）
/// 3) 频率 / 功耗 / 风扇单行小号等宽；其下留 8px 再画 4px 细进度条
fn draw_metric_card(
    ui: &mut egui::Ui, audit: &mut Audit, pal: &Palette,
    name: &str, r: Rect, title: &str, color: Color32,
    temp: Option<f64>, util: Option<f64>, mhz: Option<f64>, watts: Option<f64>, rpm: Option<f64>,
    wide: bool,
) {
    ui.painter().rect_filled(r, 10.0, pal.card);
    ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    audit.push(name, r);
    let pad = if wide { 14.0 } else { 12.0 };
    ui.painter().circle_filled(Pos2::new(r.min.x + pad + 2.5, r.min.y + 12.0), 2.5, color);
    let ft = font(10.5, false);
    audit.check_text(&format!("{name}.title"), title, ft.clone(), r.width() - pad * 2.0 - 10.0, ui.ctx());
    ui.painter().text(Pos2::new(r.min.x + pad + 9.0, r.min.y + 12.0), Align2::LEFT_CENTER, title, ft, pal.muted);

    let (l1x, v1x, l2x, v2x, vw) = if wide {
        (r.min.x + 14.0, r.min.x + 54.0, r.min.x + 152.0, r.min.x + 188.0, 80.0)
    } else {
        (r.min.x + 12.0, r.min.x + 43.0, r.min.x + 131.0, r.min.x + 163.0, 72.0)
    };
    let fl = font(11.5, false);
    let fv = font(FS_NUM, true);
    let temp_s = fmt_temp(temp);
    let util_s = fmt_pct(util);
    audit.check_text(&format!("{name}.tlabel"), "温度", fl.clone(), 32.0, ui.ctx());
    ui.painter().text(Pos2::new(l1x, r.min.y + 32.0), Align2::LEFT_CENTER, "温度", fl.clone(), pal.muted);
    audit.check_text(&format!("{name}.temp"), &temp_s, fv.clone(), vw, ui.ctx());
    ui.painter().text(Pos2::new(v1x + vw, r.min.y + 32.0), Align2::RIGHT_CENTER, &temp_s, fv.clone(), pal.text);
    audit.check_text(&format!("{name}.ulabel"), "占用", fl.clone(), 32.0, ui.ctx());
    ui.painter().text(Pos2::new(l2x, r.min.y + 32.0), Align2::LEFT_CENTER, "占用", fl, pal.muted);
    audit.check_text(&format!("{name}.util"), &util_s, fv.clone(), vw, ui.ctx());
    ui.painter().text(Pos2::new(v2x + vw, r.min.y + 32.0), Align2::RIGHT_CENTER, &util_s, fv, pal.text);

    let line3 = format!("频率 {} · 功耗 {} · 风扇 {}", fmt_mhz(mhz), fmt_watt(watts), fmt_rpm(rpm));
    let f3 = font(if wide { 10.0 } else { 9.0 }, true);
    let inner_w = r.width() - pad * 2.0;
    audit.check_text(&format!("{name}.meta"), &line3, f3.clone(), inner_w, ui.ctx());
    ui.painter().text(Pos2::new(r.min.x + pad, r.min.y + 54.0), Align2::LEFT_CENTER, &line3, f3, pal.muted);

    let bar = rect(r.min.x + pad, r.min.y + 68.0, inner_w, 4.0);
    ui.painter().rect_filled(bar, 2.0, pal.card_alt);
    let ratio = (temp.unwrap_or(0.0) / 100.0).clamp(0.0, 1.0) as f32;
    if ratio > 0.0 {
        ui.painter().rect_filled(rect(bar.min.x, bar.min.y, bar.width() * ratio, 4.0), 2.0, color);
    }
}

/// 低存在感幽灵按钮：常态仅 muted 文字，hover 才有微亮底，激活态仅小圆点 + accent 文字。
fn ghost_button(
    ui: &mut egui::Ui, audit: &mut Audit, pal: &Palette,
    name: &str, r: Rect, label: &str, active: bool, tip: &str,
) -> bool {
    let resp = ui.allocate_rect(r, Sense::click());
    resp.clone().on_hover_text(tip);
    if resp.hovered() { ui.painter().rect_filled(r, 6.0, pal.card_alt); }
    let f = font(FS_CAPTION, false);
    let col = if active { pal.accent } else if resp.hovered() { pal.text } else { pal.muted };
    if active {
        ui.painter().circle_filled(Pos2::new(r.min.x + 7.0, r.center().y), 2.0, pal.accent);
        audit.check_text(name, label, f.clone(), r.width() - 12.0, ui.ctx());
        ui.painter().text(Pos2::new(r.min.x + 12.0, r.center().y), Align2::LEFT_CENTER, label, f, col);
    } else {
        audit.check_text(name, label, f.clone(), r.width() - 4.0, ui.ctx());
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, f, col);
    }
    audit.push(name, r);
    resp.clicked()
}

fn icon_close_button(ui: &mut egui::Ui, audit: &mut Audit, pal: &Palette, name: &str, r: Rect, tip: &str) -> bool {
    let resp = ui.allocate_rect(r, Sense::click());
    resp.clone().on_hover_text(tip);
    if resp.hovered() { ui.painter().rect_filled(r, 6.0, pal.card_alt); }
    let c = r.center();
    let s = 4.2;
    let col = if resp.hovered() { pal.bad } else { pal.muted };
    ui.painter().line_segment([Pos2::new(c.x - s, c.y - s), Pos2::new(c.x + s, c.y + s)], Stroke::new(1.4_f32, col));
    ui.painter().line_segment([Pos2::new(c.x - s, c.y + s), Pos2::new(c.x + s, c.y - s)], Stroke::new(1.4_f32, col));
    audit.push(name, r);
    resp.clicked()
}

fn fmt_temp(v: Option<f64>) -> String { v.map(|x| format!("{x:.0}°C")).unwrap_or_else(|| "--°C".into()) }
fn fmt_pct(v: Option<f64>) -> String { v.map(|x| format!("{x:.0}%")).unwrap_or_else(|| "--%".into()) }
fn fmt_watt(v: Option<f64>) -> String { v.map(|x| format!("{x:.1} W")).unwrap_or_else(|| "-- W".into()) }
fn fmt_rpm(v: Option<f64>) -> String { v.map(|x| format!("{x:.0} RPM")).unwrap_or_else(|| "-- RPM".into()) }
fn fmt_mhz(v: Option<f64>) -> String { v.map(|x| format!("{x:.0} MHz")).unwrap_or_else(|| "-- MHz".into()) }
fn fmt_batt(v: Option<f64>) -> String { v.map(|x| format!("{x:.0}%")).unwrap_or_else(|| "--%".into()) }

/// 内存行：总内存为 0 视为读取失败，显示 -- 而不是伪造 0%。
fn memory_line(total_mb: u32, free_mb: u32) -> (String, f32) {
    if total_mb == 0 {
        return ("内存 --（读取失败）".into(), 0.0);
    }
    let used = (total_mb as f64 - free_mb as f64).max(0.0);
    let pct = (used / total_mb as f64 * 100.0).clamp(0.0, 100.0);
    (format!("内存 {pct:.0}% · 已用 {:.1}/{:.1} GB", used / 1024.0, total_mb as f64 / 1024.0), pct as f32 / 100.0)
}

/// 状态行：每个数值都带明确标签，避免“性能 · 自定义 · 80%”这种无法辨认的写法。
fn status_line(snap: &TelemetrySnapshot) -> String {
    format!("EC电源 {} · EC风扇 {} · 电量 {}", power_name(snap.power_mode), fan_name(snap.fan_mode), fmt_batt(snap.battery_percent))
}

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

fn power_pills(ui: &mut egui::Ui, audit: &mut Audit, pal: &Palette, snap: &TelemetrySnapshot, y: f32, x0: f32, w: f32, gap: f32, h: f32, out: &mut MiniUiOutcome) {
    let bw = (w - gap * 3.0) / 4.0;
    for (i, (mode, label)) in [(1, "省电"), (0, "安静"), (3, "均衡"), (2, "性能")].iter().enumerate() {
        let active = snap.power_mode == *mode;
        let fill = if active { Some(pal.accent_orange) } else { None };
        let tc = if active { Some(pal.accent_text) } else { None };
        // 通过独立绘制保持与 chip 一致的审计
        let r = rect(x0 + i as f32 * (bw + gap), y, bw, h);
        let f = font(FS_CAPTION, false);
        audit.check_text(&format!("mini.p{}", mode), label, f.clone(), bw - 4.0, ui.ctx());
        ui.painter().rect_filled(r, 6.0, fill.unwrap_or(pal.card_alt));
        ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0_f32, fill.unwrap_or(pal.border)), egui::StrokeKind::Inside);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, f, tc.unwrap_or(pal.text));
        audit.push(&format!("mini.p{}", mode), r);
        let resp = ui.interact(r, ui.id().with(format!("mini.power.{}", mode)), Sense::click());
        resp.clone().on_hover_text(format!("切换到「{}」档（同步 Windows 电源计划）", label));
        if resp.clicked() { out.power_clicked = Some(*mode); }
    }
}

pub fn paint(
    ctx: &egui::Context, state: &mut MiniState, snap: &TelemetrySnapshot,
    pal: &Palette, audit: &mut Audit,
) -> MiniUiOutcome {
    let mut outcome = MiniUiOutcome { exit_clicked: false, drag_requested: false, power_clicked: None };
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
    if ghost_button(ui, audit, pal, "mini.vert", rect(244.0, 9.0, 42.0, 22.0), "竖排", false,
        "切换为竖排布局（自动保存）") { state.toggle_layout(); }
    if ghost_button(ui, audit, pal, "mini.top", rect(290.0, 9.0, 42.0, 22.0), "置顶", state.topmost,
        "小窗始终置顶于其它窗口（自动保存）") { state.topmost = !state.topmost; }
    if ghost_button(ui, audit, pal, "mini.fs", rect(336.0, 9.0, 50.0, 22.0), "仅全屏", state.fullscreen_only,
        "仅在全屏游戏时显示小窗（自动保存）") { state.fullscreen_only = !state.fullscreen_only; }
    if ghost_button(ui, audit, pal, "mini.op", rect(390.0, 9.0, 46.0, 22.0), &format!("{}%", state.opacity_pct), state.opacity_pct != 100,
        "点击循环透明度 100% → 75% → 50% → 30%（自动保存）") { state.cycle_opacity(); }
    if icon_close_button(ui, audit, pal, "mini.close", rect(486.0, 9.0, 24.0, 22.0),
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
        draw_metric_card(ui, audit, pal, &format!("mini.{}.card", tag), rect(x, 38.0, 247.0, 86.0),
            name, col, temp, util, mhz, watts, rpm, false);
    }
    let (mem_text, mem_ratio) = memory_line(snap.total_ram_mb, snap.ram_free_mb);
    c_text(ui, audit, "mini.ram", rect(8.0, 130.0, 196.0, 16.0), &mem_text, 10.0, pal.text, true, Align2::LEFT_CENTER);
    ui.painter().rect_filled(rect(212.0, 136.0, 58.0, 4.0), 2.0, pal.card_alt);
    ui.painter().rect_filled(rect(212.0, 136.0, 58.0 * mem_ratio, 4.0), 2.0, pal.accent);
    c_text(ui, audit, "mini.status", rect(280.0, 130.0, 232.0, 16.0), &status_line(snap),
        9.5, pal.muted, false, Align2::RIGHT_CENTER);
    power_pills(ui, audit, pal, snap, 150.0, 8.0, 504.0, 10.0, 18.0, out);
}

fn paint_column(
    ui: &mut egui::Ui, state: &mut MiniState, snap: &TelemetrySnapshot,
    pal: &Palette, audit: &mut Audit, out: &mut MiniUiOutcome,
) {
    title_bar(ui, audit, pal, rect(8.0, 8.0, 250.0, 24.0), snap, out);
    if icon_close_button(ui, audit, pal, "mini.close", rect(266.0, 9.0, 24.0, 22.0),
        "关闭监控小窗，可双击托盘图标或菜单重新唤出") { out.exit_clicked = true; }
    if ghost_button(ui, audit, pal, "mini.horiz", rect(8.0, 38.0, 60.0, 22.0), "横排", false,
        "切换为横排布局（自动保存）") { state.toggle_layout(); }
    if ghost_button(ui, audit, pal, "mini.top", rect(76.0, 38.0, 60.0, 22.0), "置顶", state.topmost,
        "小窗始终置顶于其它窗口（自动保存）") { state.topmost = !state.topmost; }
    if ghost_button(ui, audit, pal, "mini.fs", rect(144.0, 38.0, 76.0, 22.0), "仅全屏", state.fullscreen_only,
        "仅在全屏游戏时显示小窗（自动保存）") { state.fullscreen_only = !state.fullscreen_only; }
    if ghost_button(ui, audit, pal, "mini.op", rect(228.0, 38.0, 56.0, 22.0), &format!("{}%", state.opacity_pct), state.opacity_pct != 100,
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
        draw_metric_card(ui, audit, pal, &format!("mini.c.{}.card", tag), rect(8.0, y, 284.0, 86.0),
            name, col, temp, util, mhz, watts, rpm, true);
    }
    let (mem_text, _) = memory_line(snap.total_ram_mb, snap.ram_free_mb);
    c_text(ui, audit, "mini.c.ram", rect(8.0, 256.0, 284.0, 16.0), &mem_text, 10.0, pal.text, true, Align2::LEFT_CENTER);
    c_text(ui, audit, "mini.c.status", rect(8.0, 274.0, 284.0, 16.0), &status_line(snap),
        10.0, pal.muted, false, Align2::LEFT_CENTER);
    power_pills(ui, audit, pal, snap, 292.0, 8.0, 284.0, 10.0, 20.0, out);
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

/// 首次打开且没有保存位置时的默认位置：主屏右上角，距顶部/右侧各 16 逻辑像素。
pub fn default_mini_pos(size: [f32; 2], screen: [f32; 2]) -> [f32; 2] {
    const MARGIN: f32 = 16.0;
    let x = (screen[0] - size[0] - MARGIN).max(8.0);
    [x, MARGIN.max(8.0)]
}

/// 横排/竖排切换后的重新定位：
/// 窗口中心在主屏右半边时保持右边缘不动（右上角小窗切换后仍贴右边缘），
/// 在左半边时保持左边缘不动；最后按新尺寸做越界钳制。
pub fn reposition_after_layout(pos: [f32; 2], old_size: [f32; 2], new_size: [f32; 2], screen: [f32; 2]) -> [f32; 2] {
    let center_x = pos[0] + old_size[0] * 0.5;
    let mut next = pos;
    if center_x > screen[0] * 0.5 {
        next[0] = pos[0] + old_size[0] - new_size[0];
    }
    clamp_mini_pos(next, new_size, screen)
}

#[cfg(test)]
mod tests {
    use super::{default_mini_pos, fmt_batt, fmt_mhz, fmt_rpm, fmt_temp, fmt_watt, memory_line,
        reposition_after_layout, status_line, MiniLayout, MiniState};

    #[test]
    fn clamp_mini_pos_allows_multi_monitor_and_rejects_extremes() {
        let s = [1920.0, 1080.0];
        assert_eq!(super::clamp_mini_pos([-800.0, 100.0], [520.0, 176.0], s), [-800.0, 100.0]);
        assert_eq!(super::clamp_mini_pos([-100.0, -50.0], [520.0, 176.0], s), [-100.0, 8.0]);
        assert_eq!(super::clamp_mini_pos([9999.0, 9999.0], [520.0, 176.0], s), [8.0, 8.0]);
        assert_eq!(super::clamp_mini_pos([f32::NAN, 100.0], [300.0, 320.0], s), [8.0, 100.0]);
    }

    #[test]
    fn default_position_is_top_right_with_margin() {
        let pos = default_mini_pos([520.0, 176.0], [1706.6667, 960.0]);
        assert!((pos[0] - 1170.6667).abs() < 0.01, "x={}", pos[0]);
        assert_eq!(pos[1], 16.0);
        assert_eq!(default_mini_pos([520.0, 176.0], [320.0, 240.0]), [8.0, 16.0]);
    }

    #[test]
    fn layout_switch_resizes_position_and_keeps_right_edge() {
        let screen = [1706.6667, 960.0];
        let row = default_mini_pos([520.0, 176.0], screen);
        let col = reposition_after_layout(row, [520.0, 176.0], [300.0, 320.0], screen);
        // 右上角横排切竖排：右边缘保持 1690.6667 不变
        assert!((col[0] - (row[0] + 220.0)).abs() < 0.01, "col x={}", col[0]);
        assert!((col[0] + 300.0 - (row[0] + 520.0)).abs() < 0.01);
        assert_eq!(col[1], 16.0);
        // 竖排切回横排恢复原位置
        let back = reposition_after_layout(col, [300.0, 320.0], [520.0, 176.0], screen);
        assert!((back[0] - row[0]).abs() < 0.01);
        assert_eq!(back[1], 16.0);
        // 左下角切竖排：保持左边缘，并把底部钳制进屏幕
        let left = reposition_after_layout([40.0, 760.0], [520.0, 176.0], [300.0, 320.0], screen);
        assert_eq!(left[0], 40.0);
        assert!(left[1] <= 960.0 - 320.0 - 8.0 + 0.01, "y={}", left[1]);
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
        assert_eq!(fmt_temp(None), "--°C");
        assert_eq!(fmt_mhz(None), "-- MHz");
        assert_eq!(fmt_watt(None), "-- W");
        assert_eq!(fmt_rpm(None), "-- RPM");
        assert_eq!(fmt_batt(None), "--%");
        assert_eq!(fmt_batt(Some(76.4)), "76%");
        assert_eq!(fmt_temp(Some(67.0)), "67°C");
        assert_eq!(fmt_mhz(Some(4137.0)), "4137 MHz");
    }

    #[test]
    fn memory_and_status_lines_are_labeled_and_degrade_honestly() {
        let (ok, ratio) = memory_line(32768, 16384);
        assert!(ok.contains("内存 50%"), "{ok}");
        assert!(ok.contains("已用 16.0/32.0 GB"), "{ok}");
        assert!((ratio - 0.5).abs() < 1e-4);
        let (failed, zero) = memory_line(0, 0);
        assert_eq!(failed, "内存 --（读取失败）");
        assert_eq!(zero, 0.0);
        let mut snap = crate::core::telemetry::TelemetrySnapshot::empty();
        snap.power_mode = 2;
        snap.fan_mode = 6;
        snap.battery_percent = Some(80.0);
        let line = status_line(&snap);
        assert!(line.contains("EC电源 性能"), "{line}");
        assert!(line.contains("EC风扇 自定义"), "{line}");
        assert!(line.contains("电量 80%"), "{line}");
    }
}

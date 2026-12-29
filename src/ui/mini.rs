//! 托盘监控小窗：横排 520×176 / 竖排 300×290（顶部强制两行），
//! 复用 Arc<Mutex<TelemetrySnapshot>>，所有控件按显式矩形排布以保证 0 重叠/0 裁切。

use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, vec2};

use crate::core::telemetry::TelemetrySnapshot;
use crate::ui::audit::Audit;
use crate::ui::theme::{ellipsis_middle, font, Palette};

pub const ROW_SIZE: [f32; 2] = [520.0, 176.0];
pub const COLUMN_SIZE: [f32; 2] = [300.0, 290.0];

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
    pub opacity_pct: i32,      // 100 / 75 / 50 / 30
    pub topmost: bool,
    pub fullscreen_only: bool,
    pub dark: bool,
    pub exit: bool,
}

impl Default for MiniState {
    fn default() -> Self {
        Self {
            layout: MiniLayout::Row,
            opacity_pct: 100,
            topmost: true,
            fullscreen_only: false,
            dark: true,
            exit: false,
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
        ui.painter().text(
            Pos2::new(r.min.x + 6.0, top + 3.0), Align2::LEFT_TOP, t, f, pal.muted,
        );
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
    ui.painter().rect_filled(r, 5.0, fill);
    ui.painter().rect_stroke(r, 5.0, Stroke::new(1.0_f32, stroke_col), egui::StrokeKind::Inside);
    let f = font(11.0, false);
    audit.check_text(name, label, f.clone(), r.width() - 4.0, ui.ctx());
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, f, if active { pal.accent } else { pal.text });
    audit.push(name, r);
    resp.clicked()
}

fn fmt_temp(v: Option<f64>) -> String {
    format!("{:>6.1}°C", v.unwrap_or(0.0))
}
fn fmt_pct(v: Option<f64>) -> String {
    format!("{:>5.1}%", v.unwrap_or(0.0))
}
fn fmt_watt(v: Option<f64>) -> String {
    format!("{:>6.1} W", v.unwrap_or(0.0))
}
fn fmt_rpm(v: Option<f64>) -> String {
    format!("{:>6.0} RPM", v.unwrap_or(0.0))
}

fn power_name(mode: i32) -> &'static str {
    match mode { 1 => "☾ 省电", 0 => "◐ 安静", 3 => "✦ 均衡", _ => "⚡ 性能" }
}

/// 绘制小窗；返回是否有按钮请求退出。
pub fn paint(
    ctx: &egui::Context, state: &mut MiniState, snap: &TelemetrySnapshot,
    pal: &Palette, audit: &mut Audit,
) -> MiniUiOutcome {
    let mut outcome = MiniUiOutcome { exit_clicked: false };

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(pal.bg))
        .show(ctx, |ui| {
            let Rect { min: _, max: _ } = ui.available_rect_before_wrap();
            match state.layout {
                MiniLayout::Row => paint_row(ui, state, snap, pal, audit, &mut outcome),
                MiniLayout::Column => paint_column(ui, state, snap, pal, audit, &mut outcome),
            }
        });
    outcome
}

fn paint_row(
    ui: &mut egui::Ui, state: &mut MiniState, snap: &TelemetrySnapshot,
    pal: &Palette, audit: &mut Audit, out: &mut MiniUiOutcome,
) {
    // 顶栏：标题 / 电池 / 关闭
    draw_cell(ui, audit, pal, "row.title", rect(4.0, 4.0, 300.0, 24.0), None,
        &[("ClevoHelper · 性能监控".into(), 13.0, false, pal.text)]);
    draw_cell(ui, audit, pal, "row.battery", rect(308.0, 4.0, 142.0, 24.0), None,
        &[(format!("电池 {:>5.1}%", snap.battery_percent.unwrap_or(0.0)), 12.0, true, pal.good)]);
    if draw_button(ui, audit, pal, "row.close", rect(454.0, 4.0, 62.0, 24.0), "关闭", false) {
        out.exit_clicked = true;
    }

    // 4 张指标卡（y=32..124），等宽右对齐固定宽度
    let xs = [4.0_f32, 132.0, 260.0, 388.0];
    let cards: [(&str, Vec<(String, f32, bool, Color32)>); 4] = [
        ("row.cpu", vec![
            (fmt_temp(snap.cpu_temp), 18.0, true, pal.accent),
            (format!("负载 {}", fmt_pct(snap.cpu_util)), 10.5, true, pal.muted),
        ]),
        ("row.gpu", vec![
            (fmt_temp(snap.gpu_temp), 18.0, true, pal.accent),
            (format!("负载 {}", fmt_pct(snap.gpu_util)), 10.5, true, pal.muted),
        ]),
        ("row.power", vec![
            (fmt_watt(snap.cpu_watts), 18.0, true, pal.warn),
            (format!("GPU {}", fmt_watt(snap.gpu_watts)), 10.5, true, pal.muted),
        ]),
        ("row.fan", vec![
            (fmt_rpm(snap.cpu_fan_rpm), 16.0, true, pal.good),
            (format!("GPU {}", fmt_rpm(snap.gpu_fan_rpm)), 10.5, true, pal.muted),
        ]),
    ];
    for (i, (name, lines)) in cards.iter().enumerate() {
        let titles = ["CPU 核心", "GPU 核心", "功耗释放", "散热风扇"];
        draw_cell(ui, audit, pal, name, rect(xs[i], 32.0, 124.0, 92.0), Some(titles[i]), lines);
    }

    // 底部操作条（y=132..170）
    let mut x = 4.0_f32;
    for (id, label, w, active) in [
        ("row.p1", "省电".to_string(), 54.0, snap.power_mode == 1),
        ("row.p2", "安静".to_string(), 54.0, snap.power_mode == 0),
        ("row.p3", "均衡".to_string(), 54.0, snap.power_mode == 3),
        ("row.p4", "性能".to_string(), 54.0, snap.power_mode == 2),
        ("row.top", "置顶".to_string(), 56.0, state.topmost),
        ("row.fs", "全屏隐藏".to_string(), 64.0, state.fullscreen_only),
        ("row.op", format!("透明度{}%", state.opacity_pct), 72.0, state.opacity_pct != 100),
        ("row.layout", "切换竖排".to_string(), 76.0, false),
    ] {
        if draw_button(ui, audit, pal, id, rect(x, 132.0, w, 38.0), &label, active) {
            match id {
                "row.top" => state.topmost = !state.topmost,
                "row.fs" => state.fullscreen_only = !state.fullscreen_only,
                "row.op" => state.cycle_opacity(),
                "row.layout" => state.toggle_layout(),
                _ => {}
            }
        }
        x += w + 4.0;
    }
}

fn paint_column(
    ui: &mut egui::Ui, state: &mut MiniState, snap: &TelemetrySnapshot,
    pal: &Palette, audit: &mut Audit, out: &mut MiniUiOutcome,
) {
    // 第 1 行：仅标题（严禁叠字）
    draw_cell(ui, audit, pal, "col.title", rect(4.0, 4.0, 292.0, 24.0), None,
        &[("ClevoHelper · 性能监控".into(), 13.0, false, pal.text)]);

    // 第 2 行：模式 / 置顶 / 仅全屏 / 透明度 / 关闭
    let buttons: [(&str, String, f32, bool); 5] = [
        ("col.mode", power_name(snap.power_mode).to_string(), 56.0, false),
        ("col.top", "置顶".to_string(), 44.0, state.topmost),
        ("col.fs", "仅全屏".to_string(), 52.0, state.fullscreen_only),
        ("col.op", format!("{}%", state.opacity_pct), 60.0, state.opacity_pct != 100),
        ("col.close", "关闭".to_string(), 64.0, false),
    ];
    let mut x = 4.0_f32;
    for (id, label, w, active) in buttons {
        if draw_button(ui, audit, pal, id, rect(x, 30.0, w, 30.0), &label, active) {
            match id {
                "col.top" => state.topmost = !state.topmost,
                "col.fs" => state.fullscreen_only = !state.fullscreen_only,
                "col.op" => state.cycle_opacity(),
                "col.close" => out.exit_clicked = true,
                _ => {}
            }
        }
        x += w + 4.0;
    }

    // 指标区：4 行 × 2 列，显式矩形
    let xs = [4.0_f32, 154.0];
    let ys = [66.0_f32, 122.0, 178.0, 234.0];
    let cells: [(&str, &str, Vec<(String, f32, bool, Color32)>); 8] = [
        ("col.cpu", "CPU", vec![(fmt_temp(snap.cpu_temp), 16.0, true, pal.accent), (format!("负载 {}", fmt_pct(snap.cpu_util)), 10.0, true, pal.muted)]),
        ("col.gpu", "GPU", vec![(fmt_temp(snap.gpu_temp), 16.0, true, pal.accent), (format!("负载 {}", fmt_pct(snap.gpu_util)), 10.0, true, pal.muted)]),
        ("col.cpuw", "CPU 功耗", vec![(fmt_watt(snap.cpu_watts), 16.0, true, pal.warn)]),
        ("col.gpuw", "GPU 功耗", vec![(fmt_watt(snap.gpu_watts), 16.0, true, pal.warn)]),
        ("col.cpufan", "CPU 风扇", vec![(fmt_rpm(snap.cpu_fan_rpm), 15.0, true, pal.good), (format!("占空比 {}", fmt_pct(snap.cpu_fan_duty)), 10.0, true, pal.muted)]),
        ("col.gpufan", "GPU 风扇", vec![(fmt_rpm(snap.gpu_fan_rpm), 15.0, true, pal.good), (format!("占空比 {}", fmt_pct(snap.gpu_fan_duty)), 10.0, true, pal.muted)]),
        ("col.batt", "电池 / 充电", vec![(format!("{:>5.1}%", snap.battery_percent.unwrap_or(0.0)), 15.0, true, pal.good), (format!("充到 {}%", snap.charger_stop), 10.0, true, pal.muted)]),
        ("col.path", "状态 / 路径", vec![(power_name(snap.power_mode).into(), 14.0, false, pal.text),
            (ellipsis_middle(&snap.err.clone().unwrap_or_else(|| r"C:\Users\yeguang\AppData\Local\ClevoHelper\logs\InsydeDCHU-AcpiBridge-diagnostics-2026.log".into()), 18), 9.5, false, pal.muted)]),
    ];
    for (i, (name, title, lines)) in cells.iter().enumerate() {
        let col = i % 2;
        let row = i / 2;
        draw_cell(ui, audit, pal, name, rect(xs[col], ys[row], 142.0, 50.0), Some(title), lines);
    }
}

pub fn color32_hex(rgb: u32) -> Color32 {
    crate::ui::theme::from_hex(rgb)
}


//! 真实 4 节点风扇曲线：绘图区四周强制安全内边距（左 38 / 右 48 / 上 20 / 下 24），
//! 常驻只保留坐标轴刻度；节点数值仅在悬停 / 拖动 / 微调 / 选中时以气泡浮出。

use egui::{Align2, Pos2};
use std::sync::Arc;

use crate::core::telemetry::TelemetrySnapshot;
use crate::core::worker::{WriteKind, Worker};
use crate::ui::canvas::Canvas;
use crate::ui::dash::{BOT_RIGHT_W, BOT_RIGHT_X, BOT_Y};
use crate::ui::main_state::MainState;
use crate::ui::main_win::enqueue;
use crate::ui::theme::from_hex;

const PLOT_LEFT_PAD: f32 = 38.0;
const PLOT_RIGHT_PAD: f32 = 48.0;
const PLOT_TOP_PAD: f32 = 20.0;
const PLOT_BOTTOM_PAD: f32 = 24.0;
const CHART_TOP: f32 = BOT_Y + 36.0;     // 360：页签下方绘图容器顶
const CHART_BOTTOM: f32 = BOT_Y + 128.0; // 452：容器底，下方接节点编辑行
const PX: f32 = BOT_RIGHT_X + PLOT_LEFT_PAD; // 501
const PW: f32 = BOT_RIGHT_W - PLOT_LEFT_PAD - PLOT_RIGHT_PAD; // 415
const PY: f32 = CHART_TOP + PLOT_TOP_PAD; // 380：100%
const PH: f32 = (CHART_BOTTOM - CHART_TOP) - PLOT_TOP_PAD - PLOT_BOTTOM_PAD; // 48：100% → 0%
const BUBBLE_W: f32 = 86.0;
const BUBBLE_H: f32 = 18.0;

fn x_of_temp(t: f32) -> f32 { PX + ((t - 40.0) / 60.0).clamp(0.0, 1.0) * PW }
fn y_of_duty(d: f32) -> f32 { PY + PH - (d / 100.0).clamp(0.0, 1.0) * PH }

/// 在当前 CPU 温度处对 4 节点折线线性插值，得到对应目标占空比
fn duty_at(nodes: &[(f32, f32); 4], t: f32) -> f32 {
    for w in nodes.windows(2) {
        if t >= w[0].0 && t <= w[1].0 {
            let span = (w[1].0 - w[0].0).max(0.001);
            let k = ((t - w[0].0) / span).clamp(0.0, 1.0);
            return w[0].1 + (w[1].1 - w[0].1) * k;
        }
    }
    if t < nodes[0].0 { nodes[0].1 } else { nodes[3].1 }
}

fn node_row(c: &mut Canvas, st: &mut MainState, row: usize, hover_node: &mut Option<usize>) {
    let p = c.pal;
    let y = BOT_Y + 130.0 + row as f32 * 30.0;
    let idp = format!("curve.n{}", row + 2);
    let (t, d) = if row == 0 { (st.t2, st.d2) } else { (st.t3, st.d3) };
    let x = BOT_RIGHT_X + 12.0;
    if c.ui.input(|i| i.pointer.hover_pos()).map(|pt| c.r(x, y, 388.0, 26.0).contains(pt)).unwrap_or(false) {
        *hover_node = Some(row + 1);
    }
    c.text(&format!("{}.label", idp), x, y, 56.0, 26.0,
        &format!("节点 {}", row + 2), 11.0, p.text, false, Align2::LEFT_CENTER);
    c.text(&format!("{}.tlabel", idp), x + 68.0, y, 32.0, 26.0, "温度", 11.0, p.muted, false, Align2::LEFT_CENTER);
    let (t_minus, t_plus) = c.stepper(&format!("{}.temp", idp), x + 106.0, y, 116.0, 26.0,
        &format!("{}°C", t), "每次 +/-5°C，写后从 block 13 读回校验");
    let dt = if t_minus { -5 } else if t_plus { 5 } else { 0 };
    c.text(&format!("{}.dlabel", idp), x + 234.0, y, 32.0, 26.0, "转速", 11.0, p.muted, false, Align2::LEFT_CENTER);
    let (d_minus, d_plus) = c.stepper(&format!("{}.duty", idp), x + 272.0, y, 116.0, 26.0,
        &format!("{}%", d), "每次 +/-5%，写后从 block 13 读回校验");
    let dd = if d_minus { -5 } else if d_plus { 5 } else { 0 };
    let (tv, dv) = if row == 0 { (&mut st.t2, &mut st.d2) } else { (&mut st.t3, &mut st.d3) };
    *tv = (*tv + dt).clamp(45, 95);
    *dv = (*dv + dd).clamp(20, 100);
    if dt != 0 || dd != 0 {
        st.curve_dirty = true; st.curve_preset = 3;
        st.curve_last_edit_at = Some(std::time::Instant::now());
        st.curve_selected = Some(row + 1);
    }
}

fn bubble_pos(pt: Pos2) -> Pos2 {
    let x = (pt.x - BUBBLE_W * 0.5).clamp(PX, PX + PW - BUBBLE_W);
    let mut y = pt.y - BUBBLE_H - 10.0;
    if y < PY - 2.0 { y = pt.y + 10.0; }
    y = y.clamp(PY - 2.0, PY + PH - BUBBLE_H);
    Pos2::new(x, y)
}

pub fn paint(c: &mut Canvas, st: &mut MainState, snap: &TelemetrySnapshot, worker: Option<&Arc<Worker>>) {
    let p = c.pal;
    let grid = if p.dark { from_hex(0x303644) } else { from_hex(0xD4DCEA) };
    // 坐标轴：只保留 25/50/75/100% 与 40/60/80/100°C
    for &duty in &[25, 50, 75, 100] {
        let y = y_of_duty(duty as f32);
        c.line(Pos2::new(PX, y), Pos2::new(PX + PW, y), grid, 0.8);
        c.text(&format!("curve.y.{}", duty), BOT_RIGHT_X + 4.0, y - 6.0, 28.0, 12.0,
            &format!("{}%", duty), 8.5, p.muted, true, Align2::RIGHT_CENTER);
    }
    c.line(Pos2::new(PX, PY + PH), Pos2::new(PX + PW, PY + PH), grid, 0.8);
    for &temp in &[40, 60, 80, 100] {
        let x = x_of_temp(temp as f32);
        c.line(Pos2::new(x, PY), Pos2::new(x, PY + PH), grid, 0.8);
        c.text(&format!("curve.x.{}", temp), x - 20.0, PY + PH + 3.0, 40.0, 12.0,
            &format!("{}°C", temp), 9.0, p.muted, true, Align2::CENTER_CENTER);
    }

    let mut nodes = [(40.0_f32, 28.0_f32), (st.t2 as f32, st.d2 as f32),
        (st.t3 as f32, st.d3 as f32), (100.0_f32, 100.0_f32)];
    let mut pts: Vec<Pos2> = nodes.iter().map(|&(t, d)| Pos2::new(x_of_temp(t), y_of_duty(d))).collect();
    let mut hover_node: Option<usize> = None;
    let mut dragged_node: Option<usize> = None;
    for i in 0..pts.len() {
        let hit = c.r(pts[i].x - 9.0, pts[i].y - 9.0, 18.0, 18.0);
        let resp = c.ui.interact(hit, c.ui.id().with(format!("curve.nodehit.{i}")), egui::Sense::click_and_drag());
        if resp.hovered() { hover_node = Some(i); }
        if resp.clicked() { st.curve_selected = Some(i); }
        if resp.dragged() && (i == 1 || i == 2) {
            dragged_node = Some(i);
            if let Some(pos) = c.ui.input(|inp| inp.pointer.interact_pos()) {
                let temp = ((((pos.x - PX) / PW) * 60.0 + 40.0).clamp(45.0, 95.0) / 5.0).round() as i32 * 5;
                let duty = ((((PY + PH - pos.y) / PH) * 100.0).clamp(20.0, 100.0) / 5.0).round() as i32 * 5;
                if i == 1 { st.t2 = temp; st.d2 = duty; } else { st.t3 = temp; st.d3 = duty; }
                st.curve_dirty = true;
                st.curve_preset = 3;
                st.curve_last_edit_at = Some(std::time::Instant::now());
                st.curve_selected = Some(i);
            }
        }
    }
    if dragged_node.is_some() {
        nodes = [(40.0, 28.0), (st.t2 as f32, st.d2 as f32), (st.t3 as f32, st.d3 as f32), (100.0, 100.0)];
        pts = nodes.iter().map(|&(t, d)| Pos2::new(x_of_temp(t), y_of_duty(d))).collect();
    }

    // 现在温度：垂直虚线 + 顶部留白处独立胶囊，永不与曲线/节点标签相撞
    if let Some(ct) = snap.cpu_temp {
        let x = x_of_temp(ct as f32);
        let mut y = PY as i32;
        while y < (PY + PH) as i32 {
            c.line(Pos2::new(x, y as f32), Pos2::new(x, (y + 3) as f32), p.accent_orange, 1.2);
            y += 6;
        }
        let label = format!("现在 {}°C", ct.round());
        let bx = (x - 38.0).clamp(PX, PX + PW - 76.0);
        let br = c.r(bx, CHART_TOP + 2.0, 76.0, 16.0);
        c.ui.painter().rect_filled(br, 8.0, p.card_alt);
        let now_fg = if p.dark { p.accent_orange } else { from_hex(0x8A4F00) };
        c.ui.painter().rect_stroke(br, 8.0, egui::Stroke::new(1.0_f32, now_fg), egui::StrokeKind::Inside);
        c.text("curve.now", br.min.x, br.min.y, br.width(), br.height(), &label, 9.5, now_fg, true, Align2::CENTER_CENTER);
    }
    for i in 0..pts.len() - 1 {
        c.line(pts[i], pts[i + 1], p.accent_blue, 2.0);
    }
    // 当前温度与曲线交点（橙色圆点），直观看出此刻目标占空比
    if let Some(ct) = snap.cpu_temp {
        let cur = Pos2::new(x_of_temp(ct as f32), y_of_duty(duty_at(&nodes, ct as f32)));
        c.circle(cur, 4.5, p.accent_orange, Some(p.card));
        c.circle(cur, 1.5, p.accent_orange, None);
    }
    for (i, &pt) in pts.iter().enumerate() {
        c.circle(pt, 4.0, p.accent_blue, Some(p.card));
        if st.curve_selected == Some(i) || hover_node == Some(i) || dragged_node == Some(i) {
            c.ui.painter().circle_stroke(pt, 7.0, egui::Stroke::new(1.5_f32, p.accent_orange));
        }
    }

    node_row(c, st, 0, &mut hover_node);
    node_row(c, st, 1, &mut hover_node);
    normalize_curve_nodes(st);

    // 悬停 / 拖动 / 微调 / 选中节点时才浮出气泡提示（80°C / 85%）
    if let Some(i) = hover_node.or(dragged_node).or(st.curve_selected) {
        let vals = [(40.0_f32, 28.0_f32), (st.t2 as f32, st.d2 as f32), (st.t3 as f32, st.d3 as f32), (100.0_f32, 100.0_f32)];
        let pt = Pos2::new(x_of_temp(vals[i].0), y_of_duty(vals[i].1));
        let pos = bubble_pos(pt);
        let br = egui::Rect::from_min_size(pos, egui::vec2(BUBBLE_W, BUBBLE_H));
        c.ui.painter().rect_filled(br, 6.0, p.card_alt);
        c.ui.painter().rect_stroke(br, 6.0, egui::Stroke::new(1.0_f32, p.accent), egui::StrokeKind::Inside);
        let label = format!("{:.0}°C / {:.0}%", vals[i].0, vals[i].1);
        c.ui.painter().text(br.center(), Align2::CENTER_CENTER, &label, crate::ui::theme::font(9.5, true), p.text);
        c.audit.push("curve.bubble", br);
    }

    let x = BOT_RIGHT_X + 12.0;
    c.text("curve.preset.label", x, 516.0, 64.0, 28.0, "曲线预设", 11.5, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label, t2, d2, t3, d3)) in curve_presets().iter().enumerate() {
        if c.chip(id, x + 80.0 + i as f32 * 80.0, 516.0, 68.0, 28.0, label, st.curve_preset == i as i32, None, None) {
            st.t2 = *t2; st.d2 = *d2; st.t3 = *t3; st.d3 = *d3; st.curve_preset = i as i32;
            st.curve_dirty = true;
            st.curve_last_edit_at = Some(std::time::Instant::now());
            st.log(format!("曲线预设：{}（点应用写入 EC）", label));
        }
    }
    if c.chip("curve.preset.3", x + 320.0, 516.0, 76.0, 28.0, "自定义", st.curve_preset == 3, None, None) {
        st.curve_preset = 3;
    }

    // 操作按钮统一 28px 高，整体右对齐到卡片内边距 16px，按钮间距 8px
    if c.chip("curve.apply", x + 209.0, 550.0, 56.0, 28.0, "应用", false, None, None) {
        st.curve_preset = 3;
        st.curve_dirty = true;
        st.curve_last_edit_at = Some(std::time::Instant::now());
        persist_fan_curve(st);
        st.log(format!("曲线已提交写队列并保存 T2={}°C/{}% T3={}°C/{}%", st.t2, st.d2, st.t3, st.d3));
        enqueue(worker, WriteKind::Curve, 0, st.curve_frame(), "curve-custom");
    }
    if c.chip("curve.save", x + 273.0, 550.0, 56.0, 28.0, "另存", false, None, None) {
        persist_fan_curve(st);
    }
    if c.chip("curve.reset", x + 337.0, 550.0, 56.0, 28.0, "重置", false, None, None) {
        st.t2 = 60; st.d2 = 45; st.t3 = 85; st.d3 = 60; st.curve_dirty = false; st.log("曲线重置为均衡");
    }
    if c.outlined_chip("curve.revert", x + 401.0, 550.0, 72.0, 28.0, "恢复初始") {
        st.curve_dirty = false; st.curve_preset = 3;
        st.log("恢复初始曲线并交回 EC Auto");
        enqueue(worker, WriteKind::FanDefaults, 0, vec![], "fan-defaults");
        enqueue(worker, WriteKind::Fan, 0, vec![], "fan-auto");
    }
}

pub fn gpu_segment(c: &mut Canvas, st: &mut MainState, worker: Option<&Arc<Worker>>) {
    let p = c.pal;
    let x = BOT_RIGHT_X + 12.0;
    let w = BOT_RIGHT_W - 24.0;
    c.panel(x, 366.0, w, 112.0, None);
    c.text("gpu.mode.label", x + 14.0, 376.0, 50.0, 30.0, "显卡", 12.0, p.text, false, Align2::LEFT_CENTER);
    let selected = st.gpu_staged.unwrap_or(st.gpu_mode).clamp(0, 2);
    for (i, (id, label)) in ["gpu.mode.0", "gpu.mode.1", "gpu.mode.2"].iter().zip(["核显", "独显", "动态"].iter()).enumerate() {
        if c.chip(id, x + 86.0 + i as f32 * 130.0, 376.0, 118.0, 30.0, label, selected == i as i32, None, None) {
            st.gpu_staged = Some(i as i32);
            let vendor = match i { 0 => 1, 1 => 2, _ => 4 };
            st.log(format!("显卡模式已暂存：{}（需重启生效，不会自动重启）", label));
            enqueue(worker, WriteKind::Gpu, vendor, vec![], label);
        }
    }
    let cur = match st.gpu_mode {
        0 => "当前生效：iGPU 核显（硬件读回）",
        1 => "当前生效：dGPU 独显（硬件读回）",
        2 => "当前生效：Dynamic 动态（硬件读回）",
        3 => "当前生效：MSHybrid 混合（硬件读回）",
        _ => "当前生效：未知（EC 读回失败）",
    };
    c.text("gpu.mode.current", x, 412.0, w, 24.0, cur, 11.0, p.text, false, Align2::CENTER_CENTER);
    let staged_txt = match st.gpu_staged {
        Some(s) if s == st.gpu_mode => format!("已暂存：{}（与当前生效一致）", ["核显", "独显", "动态"][s.clamp(0, 2) as usize]),
        Some(s) => format!("已暂存：{}（重启后生效；当前仍是 {}）",
            ["核显", "独显", "动态"][s.clamp(0, 2) as usize],
            ["核显", "独显", "动态"][st.gpu_mode.clamp(0, 2) as usize]),
        None => "未暂存切换（点击上方按钮才会暂存）".into(),
    };
    c.text("gpu.mode.staged", x, 438.0, w, 24.0, &staged_txt, 10.5, p.muted, false, Align2::CENTER_CENTER);
    c.text("gpu.mode.hint", x, 486.0, w, 28.0,
        "按钮只暂存 pre-boot 模式；不会自动重启，当前生效状态始终来自硬件读回。", 10.5, p.muted, false, Align2::LEFT_CENTER);
}

fn persist_fan_curve(st: &mut MainState) {
    let path = crate::core::settings::settings_path();
    let mut settings = crate::core::settings::Settings::load(&path);
    settings.fan_curve = Some(serde_json::json!({
        "t2": st.t2, "d2": st.d2, "t3": st.t3, "d3": st.d3
    }));
    match settings.save(&path) {
        Ok(()) => st.log(format!("曲线已保存：{}°C/{}% · {}°C/{}%", st.t2, st.d2, st.t3, st.d3)),
        Err(e) => st.log(format!("曲线保存失败：{}", e)),
    }
}

/// 保证 T2 < T3 且 D2 <= D3（符合 EC 曲线斜率与读回校验）
fn normalize_curve_nodes(st: &mut MainState) {
    st.t2 = st.t2.clamp(45, 95);
    st.t3 = st.t3.clamp(45, 95);
    st.d2 = st.d2.clamp(20, 100);
    st.d3 = st.d3.clamp(20, 100);
    if st.t3 <= st.t2 { st.t3 = (st.t2 + 5).min(95); }
    if st.t2 >= st.t3 { st.t2 = (st.t3 - 5).max(45); }
    if st.d3 < st.d2 { st.d3 = st.d2; }
}

fn curve_presets() -> [(&'static str, &'static str, i32, i32, i32, i32); 3] {
    [
        ("curve.preset.0", "静音", 55, 30, 85, 45),
        ("curve.preset.1", "均衡", 60, 45, 85, 60),
        ("curve.preset.2", "满载", 50, 60, 75, 90),
    ]
}

#[cfg(test)]
mod tests {
    use super::{bubble_pos, curve_presets, duty_at, normalize_curve_nodes, x_of_temp, y_of_duty,
        BUBBLE_H, BUBBLE_W, CHART_BOTTOM, CHART_TOP, PH, PW, PX, PY};
    use crate::ui::main_state::MainState;

    #[test]
    fn duty_interpolation_is_monotonic_and_clamped() {
        let nodes = [(40.0, 28.0), (60.0, 45.0), (85.0, 60.0), (100.0, 100.0)];
        assert_eq!(duty_at(&nodes, 20.0), 28.0);
        assert_eq!(duty_at(&nodes, 60.0), 45.0);
        assert_eq!(duty_at(&nodes, 85.0), 60.0);
        assert_eq!(duty_at(&nodes, 120.0), 100.0);
        assert!((duty_at(&nodes, 72.5) - 52.5).abs() < 0.01);
    }

    #[test]
    fn normalize_curve_nodes_enforces_order() {
        let mut st = MainState::default();
        st.t2 = 95; st.t3 = 50; st.d2 = 90; st.d3 = 30;
        normalize_curve_nodes(&mut st);
        assert!(st.t2 < st.t3 && st.t3 <= 95);
        assert!(st.d2 <= st.d3);
    }

    #[test]
    fn presets_have_monotonic_nodes() {
        for (_, _, t2, d2, t3, d3) in curve_presets() {
            assert!((45..=95).contains(&t2) && (45..=95).contains(&t3));
            assert!((20..=100).contains(&d2) && (20..=100).contains(&d3));
            assert!(t2 < t3 && d2 <= d3);
        }
    }

    #[test]
    fn plot_area_has_required_safe_padding() {
        use crate::ui::dash::{BOT_RIGHT_W, BOT_RIGHT_X, BOT_Y};
        assert_eq!(PX - BOT_RIGHT_X, 38.0, "left padding");
        assert_eq!((BOT_RIGHT_X + BOT_RIGHT_W) - (PX + PW), 48.0, "right padding");
        assert_eq!(PY - CHART_TOP, 20.0, "top padding");
        assert_eq!(CHART_BOTTOM - (PY + PH), 24.0, "bottom padding");
        // 现在温度胶囊位于顶部留白，不与页签或坐标轴文字重叠
        assert!(CHART_TOP + 2.0 >= BOT_Y + 36.0);
        assert!(CHART_TOP + 18.0 <= PY);
        assert!(CHART_BOTTOM <= BOT_Y + 130.0);
    }

    #[test]
    fn chart_coordinates_stay_in_bounds() {
        assert_eq!(x_of_temp(40.0), PX);
        assert_eq!(x_of_temp(100.0), PX + PW);
        assert_eq!(y_of_duty(100.0), PY);
        assert_eq!(y_of_duty(0.0), PY + PH);
        assert_eq!(x_of_temp(200.0), PX + PW);
        assert_eq!(y_of_duty(-50.0), PY + PH);
    }

    #[test]
    fn hover_bubble_stays_inside_chart() {
        for pt in [egui::Pos2::new(PX, PY), egui::Pos2::new(PX + PW, PY),
            egui::Pos2::new(PX, PY + PH), egui::Pos2::new(PX + PW, PY + PH),
            egui::Pos2::new(PX + 100.0, PY + 20.0)] {
            let p = bubble_pos(pt);
            assert!(p.x >= PX - 0.01 && p.x + BUBBLE_W <= PX + PW + 0.01, "x={} pt={pt:?}", p.x);
            assert!(p.y >= PY - 2.01 && p.y + BUBBLE_H <= PY + PH + 0.01, "y={} pt={pt:?}", p.y);
        }
    }
}

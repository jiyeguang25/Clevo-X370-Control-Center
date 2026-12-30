//! 真实 4 节点风扇曲线（v7.1 列比重排）：右侧 ≥44px 安全边距，90°/60%、现在 94°C、100°/100% 标签避让。

use egui::{Align2, Pos2};
use std::sync::Arc;

use crate::core::telemetry::TelemetrySnapshot;
use crate::core::worker::{WriteKind, Worker};
use crate::ui::canvas::Canvas;
use crate::ui::dash::{BOT_RIGHT_W, BOT_RIGHT_X, BOT_Y};
use crate::ui::main_state::MainState;
use crate::ui::main_win::enqueue;
use crate::ui::theme::from_hex;

const PX: f32 = 488.0;   // 40°C
const PW: f32 = 432.0;   // → 100°C 在 x=920（距卡片右 964 为 44px）
const PY: f32 = 374.0;   // 100%
const PH: f32 = 54.0;    // → 0% 在 y=428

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

fn node_row(c: &mut Canvas, st: &mut MainState, row: usize) {
    let p = c.pal;
    let y = BOT_Y + 126.0 + row as f32 * 34.0;
    let idp = format!("curve.n{}", row + 2);
    let (t, d) = if row == 0 { (st.t2, st.d2) } else { (st.t3, st.d3) };
    let x = BOT_RIGHT_X + 12.0;
    c.text(&format!("{}.label", idp), x, y, 56.0, 26.0,
        &format!("节点 {}", row + 2), 11.0, p.text, false, Align2::LEFT_CENTER);
    c.text(&format!("{}.tlabel", idp), x + 68.0, y, 32.0, 26.0, "温度", 11.0, p.muted, false, Align2::LEFT_CENTER);
    let (t_minus, t_plus) = c.stepper(&format!("{}.temp", idp), x + 106.0, y + 1.0, 116.0, 24.0,
        &format!("{}°C", t), "每次 ±5°C，写后从 block 13 读回校验");
    let dt = if t_minus { -5 } else if t_plus { 5 } else { 0 };
    c.text(&format!("{}.dlabel", idp), x + 234.0, y, 32.0, 26.0, "转速", 11.0, p.muted, false, Align2::LEFT_CENTER);
    let (d_minus, d_plus) = c.stepper(&format!("{}.duty", idp), x + 272.0, y + 1.0, 116.0, 24.0,
        &format!("{}%", d), "每次 ±5%，写后从 block 13 读回校验");
    let dd = if d_minus { -5 } else if d_plus { 5 } else { 0 };
    let (tv, dv) = if row == 0 { (&mut st.t2, &mut st.d2) } else { (&mut st.t3, &mut st.d3) };
    *tv = (*tv + dt).clamp(45, 95);
    *dv = (*dv + dd).clamp(20, 100);
    if dt != 0 || dd != 0 {
        st.curve_dirty = true; st.curve_preset = 3;
        st.curve_last_edit_at = Some(std::time::Instant::now());
    }
}

pub fn paint(c: &mut Canvas, st: &mut MainState, snap: &TelemetrySnapshot, worker: Option<&Arc<Worker>>) {
    let p = c.pal;
    let grid = if p.dark { from_hex(0x303644) } else { from_hex(0xD4DCEA) };
    for &duty in &[0, 25, 50, 75, 100] {
        let y = y_of_duty(duty as f32);
        c.line(Pos2::new(PX, y), Pos2::new(PX + PW, y), grid, 0.8);
        if duty > 0 {
            c.text(&format!("curve.y.{}", duty), BOT_RIGHT_X + 2.0, y - 5.0, 20.0, 10.0,
                &format!("{}%", duty), 8.5, p.muted, true, Align2::RIGHT_CENTER);
        }
    }
    for &temp in &[40, 60, 80, 100] {
        let x = x_of_temp(temp as f32);
        c.line(Pos2::new(x, PY), Pos2::new(x, PY + PH), grid, 0.8);
        let (lx, align) = if temp == 100 { (x - 34.0, Align2::RIGHT_CENTER) } else { (x - 17.0, Align2::CENTER_CENTER) };
        c.text(&format!("curve.x.{}", temp), lx, PY + PH + 2.0, 34.0, 12.0,
            &format!("{}°C", temp), 9.0, p.muted, true, align);
    }

    let nodes = [(40.0_f32, 28.0_f32), (st.t2 as f32, st.d2 as f32),
        (st.t3 as f32, st.d3 as f32), (100.0_f32, 100.0_f32)];
    let pts: Vec<Pos2> = nodes.iter().map(|&(t, d)| Pos2::new(x_of_temp(t), y_of_duty(d))).collect();

    if let Some(ct) = snap.cpu_temp {
        let x = x_of_temp(ct as f32);
        let mut y = PY as i32;
        while y < (PY + PH) as i32 {
            c.line(Pos2::new(x, y as f32), Pos2::new(x, (y + 3) as f32), p.accent_orange, 1.2);
            y += 6;
        }
        // 「现在 94°C」限幅在 100°/100% 标签左侧，避免贴边/重叠
        c.text("curve.now", PX + 6.0, PY + 4.0, 56.0, 12.0,
            &format!("现在 {}°C", ct.round()), 9.5, p.accent_orange, true, Align2::LEFT_CENTER);
    }
    for i in 0..pts.len() - 1 {
        c.line(pts[i], pts[i + 1], p.accent_blue, 2.0);
    }
    // 当前温度与曲线交点（橙色空心点），直观看出此刻的目标占空比
    if let Some(ct) = snap.cpu_temp {
        let cur = Pos2::new(x_of_temp(ct as f32), y_of_duty(duty_at(&nodes, ct as f32)));
        c.circle(cur, 4.5, p.accent_orange, Some(p.card));
        c.circle(cur, 1.5, p.accent_orange, None);
    }
    for (i, &pt) in pts.iter().enumerate() {
        c.circle(pt, 4.0, p.accent_blue, Some(p.card));
        let label = format!("{}°/{}%", nodes[i].0.round(), nodes[i].1.round());
        let (lx, lw, align) = if i == 3 { (PX + PW - 8.0, 52.0, Align2::RIGHT_CENTER) }
            else if i == 0 { (pt.x + 6.0, 56.0, Align2::LEFT_CENTER) }
            else { (pt.x - 28.0, 56.0, Align2::CENTER_CENTER) };
        let ly = if i == 3 { pt.y - 6.0 } else { pt.y - 15.0 };
        c.text(&format!("curve.node.{}", i), lx, ly, lw, 12.0, &label, 9.0, p.text, true, align);
    }

    node_row(c, st, 0);
    node_row(c, st, 1);
    normalize_curve_nodes(st);

    let x = BOT_RIGHT_X + 12.0;
    let (badge, bcol) = if st.curve_dirty { ("● 编辑中·未应用", p.accent_orange) } else { ("● 已同步", p.good) };
    c.text_tip("curve.sync.badge", BOT_RIGHT_X + BOT_RIGHT_W - 116.0, BOT_Y + 12.0, 104.0, 24.0,
        badge, 10.0, bcol, false, Align2::RIGHT_CENTER,
        "曲线节点改动后需点「应用」写入 EC 并读回 block 13；未应用前不会被采样覆盖");
    c.text("curve.preset.label", x, 522.0, 64.0, 26.0, "曲线预设", 11.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label, t2, d2, t3, d3)) in curve_presets().iter().enumerate() {
        if c.chip(id, x + 80.0 + i as f32 * 80.0, 523.0, 68.0, 26.0, label, st.curve_preset == i as i32, None, None) {
            st.t2 = *t2; st.d2 = *d2; st.t3 = *t3; st.d3 = *d3; st.curve_preset = i as i32;
            st.curve_dirty = true;
            st.curve_last_edit_at = Some(std::time::Instant::now());
            st.log(format!("曲线预设：{}（点应用写入 EC）", label));
        }
    }
    if c.chip("curve.preset.3", x + 320.0, 523.0, 76.0, 26.0, "自定义", st.curve_preset == 3, None, None) {
        st.curve_preset = 3;
    }

    c.text("curve.hint", x, 556.0, 230.0, 22.0, "预设点「应用」才写 EC 并读回校验", 9.5, p.muted, false, Align2::LEFT_CENTER);
    if c.chip("curve.apply", x + 236.0, 555.0, 50.0, 24.0, "应用", false, None, None) {
        st.curve_preset = 3;
        st.curve_dirty = true;
        st.curve_last_edit_at = Some(std::time::Instant::now());
        persist_fan_curve(st);
        st.log(format!("曲线已提交写队列并保存 T2={}°C/{}% T3={}°C/{}%", st.t2, st.d2, st.t3, st.d3));
        enqueue(worker, WriteKind::Curve, 0, st.curve_frame(), "curve-custom");
    }
    if c.chip("curve.save", x + 298.0, 555.0, 50.0, 24.0, "另存", false, None, None) {
        persist_fan_curve(st);
    }
    if c.chip("curve.reset", x + 360.0, 555.0, 50.0, 24.0, "重置", false, None, None) {
        st.t2 = 60; st.d2 = 45; st.t3 = 85; st.d3 = 60; st.curve_dirty = false; st.log("曲线重置为均衡");
    }
    if c.outlined_chip("curve.revert", x + 422.0, 555.0, 64.0, 24.0, "恢复初始") {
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
    c.panel(x, 366.0, w, 84.0, None);
    c.text("gpu.mode.label", x + 14.0, 376.0, 50.0, 30.0, "显卡", 12.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label)) in ["gpu.mode.0", "gpu.mode.1", "gpu.mode.2"].iter().zip(["核显", "独显", "动态"].iter()).enumerate() {
        if c.chip(id, x + 86.0 + i as f32 * 130.0, 376.0, 118.0, 30.0, label, st.gpu_mode == i as i32, None, None) {
            st.gpu_mode = i as i32;
            let vendor = match i { 0 => 1, 1 => 2, _ => 4 };
            st.log(format!("显卡模式已暂存：{}（需重启生效，不会自动重启）", label));
            enqueue(worker, WriteKind::Gpu, vendor, vec![], label);
        }
    }
    let cur = ["当前 iGPU 核显", "当前 dGPU 独显", "当前动态切换"][st.gpu_mode.clamp(0, 2) as usize];
    c.text("gpu.mode.current", x, 412.0, w, 28.0, cur, 11.0, p.text, false, Align2::CENTER_CENTER);
    c.text("gpu.mode.hint", x, 466.0, w, 28.0,
        "显卡模式是 pre-boot 暂存值，在线读回不反映暂存结果；本面板不会自动重启。", 10.5, p.muted, false, Align2::LEFT_CENTER);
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
    use super::{curve_presets, duty_at, normalize_curve_nodes, x_of_temp, y_of_duty};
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
    fn now_label_avoids_sync_badge_and_chart_bottom() {
        use super::{BOT_RIGHT_W, BOT_RIGHT_X, BOT_Y, PH, PX, PY};
        let now_left = PX + 6.0;
        let now_right = now_left + 56.0;
        let badge_left = BOT_RIGHT_X + BOT_RIGHT_W - 116.0;
        assert!(now_right < badge_left, "现在温度标签与同步徽标重叠");
        assert!(PY + 4.0 + 12.0 <= PY + PH);
        assert!(PY + PH + 14.0 < BOT_Y + 126.0);
    }

    #[test]
    fn chart_coordinates_stay_in_bounds() {
        assert_eq!(x_of_temp(40.0), 488.0);
        assert_eq!(x_of_temp(100.0), 920.0);
        assert_eq!(y_of_duty(100.0), 374.0);
        assert_eq!(y_of_duty(0.0), 428.0);
        assert_eq!(x_of_temp(200.0), 920.0);
        assert_eq!(y_of_duty(-50.0), 428.0);
    }
}




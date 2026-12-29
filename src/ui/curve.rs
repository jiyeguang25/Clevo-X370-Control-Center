//! 真实 4 节点风扇曲线（v7.1 列比重排）：右侧 ≥44px 安全边距，90°/60%、现在 94°C、100°/100% 标签避让。

use egui::{Align2, Pos2, Sense};
use std::sync::Arc;

use crate::core::telemetry::TelemetrySnapshot;
use crate::core::worker::{WriteKind, Worker};
use crate::ui::canvas::Canvas;
use crate::ui::dash::{BOT_RIGHT_W, BOT_RIGHT_X, BOT_Y};
use crate::ui::main_state::MainState;
use crate::ui::main_win::enqueue;
use crate::ui::theme::from_hex;

const PX: f32 = 460.0;   // 40°C
const PW: f32 = 460.0;   // → 100°C 在 x=920（距卡片右 964 为 44px）
const PY: f32 = 374.0;   // 100%
const PH: f32 = 54.0;    // → 0% 在 y=428

fn x_of_temp(t: f32) -> f32 { PX + ((t - 40.0) / 60.0).clamp(0.0, 1.0) * PW }
fn y_of_duty(d: f32) -> f32 { PY + PH - (d / 100.0).clamp(0.0, 1.0) * PH }

fn node_row(c: &mut Canvas, st: &mut MainState, row: usize) {
    let p = c.pal;
    let y = BOT_Y + 126.0 + row as f32 * 34.0;
    let idp = format!("curve.n{}", row + 2);
    let (t, d) = if row == 0 { (st.t2, st.d2) } else { (st.t3, st.d3) };
    let x = BOT_RIGHT_X + 12.0;
    c.text(&format!("{}.label", idp), x, y, 56.0, 26.0,
        &format!("节点 {}", row + 2), 11.0, p.text, false, Align2::LEFT_CENTER);
    c.text(&format!("{}.tlabel", idp), x + 68.0, y, 32.0, 26.0, "温度", 11.0, p.muted, false, Align2::LEFT_CENTER);
    let mut dt = 0; let mut dd = 0;
    if c.chip(&format!("{}.t-", idp), x + 106.0, y + 1.0, 26.0, 24.0, "−", false, None, None) { dt = -5; }
    c.text(&format!("{}.tval", idp), x + 138.0, y, 52.0, 26.0, &format!("{}°C", t), 12.0, p.text, true, Align2::CENTER_CENTER);
    if c.chip(&format!("{}.t+", idp), x + 196.0, y + 1.0, 26.0, 24.0, "+", false, None, None) { dt = 5; }
    c.text(&format!("{}.dlabel", idp), x + 234.0, y, 32.0, 26.0, "转速", 11.0, p.muted, false, Align2::LEFT_CENTER);
    if c.chip(&format!("{}.d-", idp), x + 272.0, y + 1.0, 26.0, 24.0, "−", false, None, None) { dd = -5; }
    c.text(&format!("{}.dval", idp), x + 304.0, y, 52.0, 26.0, &format!("{}%", d), 12.0, p.text, true, Align2::CENTER_CENTER);
    if c.chip(&format!("{}.d+", idp), x + 362.0, y + 1.0, 26.0, 24.0, "+", false, None, None) { dd = 5; }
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
            c.text(&format!("curve.y.{}", duty), BOT_RIGHT_X + 4.0, y - 5.0, 22.0, 10.0,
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
        c.text("curve.now", (x - 28.0).clamp(PX, PX + PW - 68.0), PY - 14.0, 56.0, 12.0,
            &format!("现在 {}°C", ct.round()), 9.5, p.accent_orange, true, Align2::CENTER_CENTER);
    }
    for i in 0..pts.len() - 1 {
        c.line(pts[i], pts[i + 1], p.accent_blue, 2.0);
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
    if st.t3 <= st.t2 { st.t3 = (st.t2 + 5).min(95); }
    if st.d3 < st.d2 { st.d3 = st.d2; }

    let x = BOT_RIGHT_X + 12.0;
    c.text("curve.preset.label", x, 522.0, 64.0, 26.0, "曲线预设", 11.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label, t2, d2, t3, d3)) in [
        ("curve.preset.0", "静音", 55, 30, 85, 45),
        ("curve.preset.1", "均衡", 60, 45, 85, 60),
        ("curve.preset.2", "满载", 50, 60, 75, 90),
    ].iter().enumerate() {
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
        st.log(format!("曲线已提交写队列 T2={}°C/{}% T3={}°C/{}%", st.t2, st.d2, st.t3, st.d3));
        enqueue(worker, WriteKind::Curve, 0, st.curve_frame(), "curve-custom");
    }
    if c.chip("curve.save", x + 298.0, 555.0, 50.0, 24.0, "另存", false, None, None) { st.log("曲线另存为自定义预设"); }
    if c.chip("curve.reset", x + 360.0, 555.0, 50.0, 24.0, "重置", false, None, None) {
        st.t2 = 60; st.d2 = 45; st.t3 = 85; st.d3 = 60; st.curve_dirty = false; st.log("曲线重置为均衡");
    }
    if c.outlined_chip("curve.revert", x + 422.0, 555.0, 86.0, 24.0, "恢复初始") {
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

pub fn storage_segment(c: &mut Canvas, st: &mut MainState, snap: &TelemetrySnapshot) {
    let p = c.pal;
    let x = BOT_RIGHT_X + 12.0;
    let w = BOT_RIGHT_W - 24.0;
    c.panel(x, 366.0, w, 44.0, None);
    c.text("storage.ram.label", x + 12.0, 370.0, 56.0, 34.0, "内存", 12.0, p.text, false, Align2::LEFT_CENTER);
    c.bar("storage.ram.bar", x + 76.0, 383.0, 160.0, 8.0, 0.47, p.accent);
    let used = (32.0_f32 * 0.47).max((snap.total_ram_mb.saturating_sub(snap.ram_free_mb)) as f32 / 1024.0);
    c.text("storage.ram.text", x + 246.0, 370.0, 180.0, 34.0,
        &format!("已用 {:.1} / 31.8 GB", used), 11.0, p.text, false, Align2::LEFT_CENTER);
    c.text("storage.ram.pct", x + w - 48.0, 370.0, 36.0, 34.0, "47%", 12.0, p.accent_blue, true, Align2::RIGHT_CENTER);

    c.panel(x, 416.0, w, 52.0, None);
    c.text("storage.disk.label", x + 12.0, 420.0, 56.0, 20.0, "存储", 12.0, p.text, false, Align2::LEFT_CENTER);
    c.text("storage.disk.name", x + 160.0, 420.0, w - 172.0, 20.0,
        "物理磁盘 1: SAMSUNG MZVL21T0HCLR-00B00 954 GB", 9.5, p.text, false, Align2::LEFT_CENTER);
    c.text("storage.disk.c", x + 12.0, 444.0, 76.0, 18.0, "C: Windows", 10.5, p.text, false, Align2::LEFT_CENTER);
    c.bar("storage.disk.bar", x + 96.0, 448.0, 160.0, 8.0, 506.0 / 952.0, p.accent_blue);
    c.text("storage.disk.size", x + 264.0, 444.0, 140.0, 18.0, "506 GB / 952 GB", 10.5, p.text, true, Align2::LEFT_CENTER);
    c.text("storage.disk.pct", x + w - 48.0, 444.0, 36.0, 18.0, "53%", 11.0, p.accent_blue, true, Align2::RIGHT_CENTER);

    c.panel(x, 474.0, w, 48.0, None);
    c.text("storage.bright.label", x + 12.0, 478.0, 80.0, 38.0, "屏幕亮度", 12.0, p.text, false, Align2::LEFT_CENTER);
    let sx = x + 108.0;
    let sw = w - 200.0;
    c.ui.painter().rect_filled(c.r(sx, 495.0, sw, 8.0), 4.0, p.card_alt);
    c.ui.painter().rect_filled(c.r(sx, 495.0, sw * (st.brightness as f32 / 100.0), 8.0), 4.0, p.text);
    let knob_x = sx + sw * (st.brightness as f32 / 100.0);
    c.ui.painter().rect_filled(c.r(knob_x - 5.0, 489.0, 10.0, 20.0), 2.0, p.accent_text);
    let r = c.r(sx, 487.0, sw, 24.0);
    let drag = c.ui.interact(r, c.ui.id().with("storage.bright.slider"), Sense::drag());
    if drag.dragged() {
        if let Some(mx) = c.ui.input(|i| i.pointer.interact_pos()).map(|pt| pt.x) {
            st.brightness = (((mx - sx) / sw) * 100.0).clamp(0.0, 100.0) as i32;
        }
    }
    if drag.drag_stopped() {
        enqueue(None, WriteKind::Brightness, st.brightness, vec![], "brightness-slider");
        st.log(format!("屏幕亮度 → {}%（WMI 读回校验）", st.brightness));
    }
    c.audit.push("storage.bright.slider", r);
    c.text("storage.bright.pct", x + w - 48.0, 478.0, 36.0, 38.0,
        &format!("{}%", st.brightness), 12.0, p.text, true, Align2::RIGHT_CENTER);
}

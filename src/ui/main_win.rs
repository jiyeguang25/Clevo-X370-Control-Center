//! 主窗口（980×640 逻辑像素）：标题栏 + 3 页签 + 仪表盘/灯效/系统 + 底部状态胶囊；
//! 复用同一 Arc<Mutex<TelemetrySnapshot>>，深浅主题切换。
use std::os::windows::process::CommandExt;

use egui::{Align2, Pos2};

use crate::core::settings::Settings;
use crate::core::telemetry::TelemetrySnapshot;
use crate::core::worker::{WriteCommand, WriteKind, Worker};
use std::sync::Arc;
use crate::ui::audit::{Audit, AuditReport};
use crate::ui::canvas::Canvas;
use crate::ui::main_state::MainState;
use crate::ui::theme::{configure_fonts, Palette};

pub const MAIN_SIZE: [f32; 2] = [980.0, 640.0];

pub static UI_WORKER: std::sync::Mutex<Option<Arc<Worker>>> = std::sync::Mutex::new(None);

pub fn enqueue(worker: Option<&Arc<Worker>>, kind: WriteKind, mode: i32, frame: Vec<u8>, label: &str) {
    let w = worker.cloned().or_else(|| UI_WORKER.lock().unwrap().clone());
    if let Some(w) = w {
        let _ = w.enqueue(WriteCommand { kind, mode, frame, label: label.into() });
    }
}

pub fn paint_main(c: &mut Canvas, st: &mut MainState, snap: &TelemetrySnapshot, worker: Option<&Arc<Worker>>) {
    let p = c.pal;
    // 自绘顶栏拖动（原生标题栏已关闭）
    let drag = c.ui.allocate_rect(c.r(0.0, 0.0, 900.0, 44.0), egui::Sense::drag());
    if drag.drag_started() {
        c.ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    // 标题栏
    let tex = crate::ui::assets::app_icon_texture(c.ui.ctx());
    egui::Image::new((tex.id(), egui::vec2(16.0, 16.0))).paint_at(c.ui, c.r(24.0, 18.0, 16.0, 16.0));
    c.text("main.title", 48.0, 12, 108, 28, "ClevoHelper", 18.0, p.text, false, Align2::LEFT_CENTER);
    c.chip("main.version", 160.0, 16, 42, 20, "v2.1", true, Some(p.accent), Some(p.accent_text));
    c.text_tip("main.model", 212.0, 12, 140, 28, "X17 Pro Max", 12.0, p.muted, false,
        Align2::LEFT_CENTER, "COLORFUL X17 Pro Max · Clevo X370SN · BIOS 1.07.10TCOLO");
    let ec_bad = snap.err.is_some();
    c.circle(Pos2::new(742.0, 26.0), 3.0, if ec_bad { p.accent_orange } else { p.accent_blue }, None);
    c.text_tip("main.head.cpu", 752.0, 12, 62, 28,
        &snap.cpu_temp.map(|v| format!("{}°", v.round())).unwrap_or_else(|| "--°".into()),
        11.0, if ec_bad { p.accent_orange } else { p.accent_blue }, true, Align2::LEFT_CENTER,
        "CPU 温度（蓝色圆点）；EC 异常或传感器失效时显示 --° 并转橙色");
    c.circle(Pos2::new(826.0, 26.0), 3.0, if ec_bad { p.accent_orange } else { p.accent_green }, None);
    c.text_tip("main.head.gpu", 836.0, 12, 62, 28,
        &snap.gpu_temp.map(|v| format!("{}°", v.round())).unwrap_or_else(|| "--°".into()),
        11.0, if ec_bad { p.accent_orange } else { p.accent_green }, true, Align2::LEFT_CENTER,
        "GPU 温度（绿色圆点）；EC 异常或传感器失效时显示 --° 并转橙色");
    if c.chip("main.min", 916.0, 14, 22, 22, "−", false, None, None) {
        c.ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
    if c.chip("main.close", 944.0, 14, 22, 22, "×", false, None, None) {
        st.exit_requested = true;
        c.ui.ctx().request_repaint();
    }

    // 3 页签：几何图标 + 激活态底部指示条
    for (i, (id, label)) in ["main.tab.0", "main.tab.1", "main.tab.2"].iter()
        .zip(["仪表盘", "灯效与外设", "电池与系统"].iter()).enumerate() {
        let active = st.tab == i;
        let x = 16.0 + i as f32 * 320.0;
        let r = c.r(x, 52.0, 308.0, 40.0);
        let resp = c.ui.interact(r, c.ui.id().with(id), egui::Sense::click());
        resp.clone().on_hover_text(match i {
            0 => "仪表盘：CPU/GPU 温度与负载、风扇曲线、亮度与电源模式",
            1 => "灯效与外设：键盘灯模式/取色、触控板、Win 键、FnLock 等快捷开关",
            _ => "电池与系统：充电窗口、电池健康、9 项系统开关与运维操作",
        });
        c.ui.painter().rect_filled(r, 8.0, if active { p.accent } else { p.card });
        c.ui.painter().rect_stroke(r, 8.0, egui::Stroke::new(1.0_f32,
            if active { p.accent } else { p.border }), egui::StrokeKind::Inside);
        let tc = if active { p.accent_text } else { p.text };
        // 几何图标（不依赖字体符号，杜绝方框）
        let ic = Pos2::new(r.center().x - 52.0, r.center().y);
        match i {
            0 => { c.ui.painter().rect_filled(c.r(ic.x - 4.0, ic.y - 4.0, 8.0, 8.0), 1.0, tc); }
            1 => { c.ui.painter().circle_filled(ic, 4.0, tc); }
            _ => { c.ui.painter().rect_filled(c.r(ic.x - 4.0, ic.y - 1.0, 8.0, 2.0), 1.0, tc); }
        }
        c.text(&format!("{}.label", id), r.center().x - 38.0, 52.0, 100.0, 40.0,
            label, 13.0, tc, false, Align2::LEFT_CENTER);
        if active {
            c.ui.painter().rect_filled(c.r(r.center().x - 24.0, 88.0, 48.0, 2.5), 1.0, p.accent_soft);
        }
        if resp.clicked() { st.tab = i; }
    }

    match st.tab {
        0 => super::dash::paint(c, st, snap, worker),
        1 => super::rgb::paint(c, st, snap),
        _ => super::system::paint(c, st, snap),
    }

    // 底部状态胶囊（无 OSD）
    c.panel(crate::ui::dash::LEFT_X, 602.0, 948.0, 26.0, Some(p.card_alt));
    let dot = match st.last_write_ok { Some(false) => p.bad, Some(true) => p.good, None => p.accent_blue };
    c.circle(Pos2::new(crate::ui::dash::LEFT_X + 14.0, 615.0), 4.0, dot, None);
    let prefix = match st.last_write_ok { Some(false) => "✕ ", Some(true) => "✓ ", None => "" };
    let raw = st.status_text.strip_prefix("✓ ").or_else(|| st.status_text.strip_prefix("✕ ")).unwrap_or(&st.status_text);
    // 默认仅状态点 + 极短结果词；长段 AppSettings 回读/历史日志收进「展开」区
    let short = crate::ui::theme::ellipsis_middle(raw, 18);
    c.text_tip("main.status.text", crate::ui::dash::LEFT_X + 24.0, 603, 340, 24, &format!("{}{}", prefix, short), 10.5,
        if st.last_write_ok == Some(false) { p.bad } else { p.text }, false, Align2::LEFT_CENTER, raw);
    let degraded = !snap.pdh_ok || !snap.nvml_ok || snap.err.is_some();
    if degraded {
        let reason = format!("PDH {} / NVML {}{}",
            if snap.pdh_ok { "正常" } else { "缺失" },
            if snap.nvml_ok { "正常" } else { "缺失" },
            snap.err.as_deref().map(|e| format!(" · {}", e)).unwrap_or_default());
        c.text_tip("main.status.degraded", crate::ui::dash::LEFT_X + 756.0, 603, 72, 24,
            "遥测降级", 10.0, p.accent_orange, false, Align2::RIGHT_CENTER,
            &format!("{}；缺失数值显示 --，不会伪造 0", reason));
    }
    let err_count = st.status_log.iter()
        .filter(|l| l.contains("写入失败") || l.contains("FAIL")
            || l.contains("连续失败") || l.contains("读回不一致")).count();
    if err_count > 0 {
        c.text_tip("main.status.errcnt", crate::ui::dash::LEFT_X + 836.0, 603, 56, 24,
            &format!("✕ {} 失败", err_count), 10.0, p.bad, false, Align2::RIGHT_CENTER,
            "最近 12 条操作日志中的写入失败次数；点右侧「展开」查看带时间戳的详情");
    }
    let expand_r = c.r(crate::ui::dash::LEFT_X + 900.0, 605, 42, 20);
    if c.chip("main.status.expand", crate::ui::dash::LEFT_X + 900.0, 605, 42, 20,
        if st.status_expanded { "收起" } else { "展开" }, false, None, None) {
        st.status_expanded = !st.status_expanded;
    }
    c.ui.interact(expand_r, c.ui.id().with("main.status.expand.tip"), egui::Sense::hover())
        .on_hover_text("最近 5 条带本地时间戳的操作日志（红色=失败，绿色=成功）");
    if st.status_expanded {
        c.panel(crate::ui::dash::LEFT_X, 470.0, 948.0, 126.0, Some(p.card));
        if c.chip("main.log.clear", crate::ui::dash::LEFT_X + 896.0, 476.0, 42.0, 20.0,
            "清空", false, None, None) {
            st.status_log.clear();
            st.log("状态日志已清空");
        }
        for (i, line) in st.status_log.iter().take(5).enumerate() {
            let col = if line.contains("写入失败") || line.contains("FAIL") { p.bad }
                else if line.contains("✓") { p.good } else { p.muted };
            c.text(&format!("main.log.{}", i), crate::ui::dash::LEFT_X + 12.0, 476.0 + i as f32 * 22.0,
                924.0, 20.0, line, 10.0, col, false, Align2::LEFT_CENTER);
        }
    }
}

pub fn configure_main_ctx(ctx: &egui::Context, settings: &Settings) {
    configure_fonts(ctx);
    let pal = if settings.theme == "dark" { Palette::dark() } else { Palette::light() };
    pal.apply(ctx);
}

/// Phase 3 极值验证：3 页 × 3 分段 × 深浅主题 × 100/125/150% DPI
#[cfg(test)]
mod tests {
    use crate::ui::dash::{BOT_LEFT_W, BOT_LEFT_X, BOT_RIGHT_X, BOT_RIGHT_W, LEFT_W, LEFT_X, RIGHT_W, RIGHT_X};

    #[test]
    fn global_grid_constants_stay_consistent() {
        assert_eq!(LEFT_X, BOT_LEFT_X);
        assert_eq!(LEFT_X + LEFT_W + 12.0, RIGHT_X);
        assert_eq!(BOT_LEFT_X + BOT_LEFT_W + 12.0, BOT_RIGHT_X);
        assert_eq!(LEFT_X + LEFT_W, BOT_LEFT_X + BOT_LEFT_W);
        assert_eq!(RIGHT_X + RIGHT_W, BOT_RIGHT_X + BOT_RIGHT_W);
        assert_eq!(LEFT_X + LEFT_W + 12.0 + RIGHT_W, 964.0);
    }
}

pub fn run_stress_parent(args: &[String]) -> i32 {
    let out = args.iter().position(|a| a == "--out")
        .and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("artifacts/rust-phase3"));
    std::fs::create_dir_all(&out).expect("创建目录失败");
    let exe = std::env::current_exe().expect("current_exe");
    let mut failures = 0usize;
    let mut total = 0usize;
    for &theme in &["dark", "light"] {
        for tab in 0..3 {
            for seg in 0..4 {
                if tab != 0 && seg > 0 { continue; }
                for &scale_pct in &[100u32, 125, 150] {
                    total += 1;
                    let name = format!("main-{}-t{}-s{}-{}", theme, tab, seg, scale_pct);
                    let png = out.join(format!("{}.png", name));
                    let rep = out.join(format!("{}.json", name));
                    let _ = std::fs::remove_file(&png);
                    let _ = std::fs::remove_file(&rep);
                    let status = std::process::Command::new(&exe)
                        .args([
                            "--mock-stress-main-one",
                            "--theme", theme,
                            "--tab", &tab.to_string(),
                            "--seg", &seg.to_string(),
                            "--scale", &scale_pct.to_string(),
                            "--screenshot", png.to_str().unwrap_or(""),
                            "--report", rep.to_str().unwrap_or(""),
                        ])
                        .env("EFRAME_SCREENSHOT_TO", &png)
                        .creation_flags(crate::core::process::CREATE_NO_WINDOW)
                .env_remove("CLEVOHELPER_CLI_OUT")
                .status();
                    let report = std::fs::read_to_string(&rep).ok()
                        .and_then(|t| serde_json::from_str::<AuditReport>(&t).ok());
                    let exit_code = status.as_ref().ok().and_then(|s| s.code());
                    let ok = status.map(|s| s.success()).unwrap_or(false)
                        && png.exists() && report.as_ref().map(|r| r.pass).unwrap_or(false);
                    if !ok {
                        failures += 1;
                        let errs = report.map(|r| r.errors.join("; ")).unwrap_or_else(|| "无报告/截图".into());
                        crate::cli_println!("FAIL [{}] exit={:?} {}", name, exit_code, errs);
                    } else {
                        crate::cli_println!("RENDER {}.png  issues=0", name);
                    }
                }
            }
        }
    }
    if failures == 0 { crate::cli_println!("STRESS PASS ({} cases)", total); 0 }
    else { crate::cli_println!("STRESS FAIL {} / {}", failures, total); 1 }
}

fn arg(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1)).cloned()
}

pub fn run_stress_one(args: &[String]) -> i32 {
    let theme = arg(args, "--theme").unwrap_or_else(|| "dark".into());
    let tab: usize = arg(args, "--tab").unwrap_or_else(|| "0".into()).parse().unwrap_or(0);
    let seg: usize = arg(args, "--seg").unwrap_or_else(|| "0".into()).parse().unwrap_or(0);
    let scale: f32 = (arg(args, "--scale").unwrap_or_else(|| "100".into())
        .parse::<f32>().unwrap_or(100.0) / 100.0).clamp(0.5, 3.0);
    let report_path = arg(args, "--report").map(std::path::PathBuf::from);
    let dark = theme != "light";
    let pal = if dark { Palette::dark() } else { Palette::light() };
    let name = format!("main-{}-t{}-s{}-{}", theme, tab, seg, (scale * 100.0) as u32);
    let physical = [MAIN_SIZE[0] * scale, MAIN_SIZE[1] * scale];
    let mut opts = eframe::NativeOptions::default();
    opts.vsync = false;
    opts.viewport = egui::ViewportBuilder::default()
        .with_inner_size(physical).with_resizable(false).with_decorations(false).with_position([20.0, 20.0]);
    let case_name = name.clone();
    let res = eframe::run_native("ClevoHelper Main Stress", opts, Box::new(move |cc| {
        configure_fonts(&cc.egui_ctx);
        pal.apply(&cc.egui_ctx);
        cc.egui_ctx.set_pixels_per_point(scale);
        let mut st = MainState {
            dark, tab, dash_seg: seg.min(1), ..Default::default()
        };
        let mut snap = stress_snap();
        if seg == 3 {
            // 专项：t3=90°C/60% + 现在 94°C + 100°/100% 标签避让
            st.t3 = 90; st.d3 = 60;
            snap.cpu_temp = Some(94.0);
            snap.runtime_t = vec![40, 60, 90, 100];
            snap.runtime_raw = vec![71, 115, 153, 255];
        }
        st.sync_from_snapshot(&snap);
        Ok(Box::new(OneMain {
            state: st, snap, pal: pal.clone(),
            audit: Audit::new(case_name.clone(), MAIN_SIZE, scale),
            report_path: report_path.clone(), done: false,
        }))
    }));
    if let Err(e) = res { crate::cli_println!("FAIL [{}] {}", name, e); return 1; }
    0
}

pub fn stress_snap() -> TelemetrySnapshot {
    let mut s = crate::ui::stress::stress_snapshot();
    s.cpu_mhz = Some(6000.0); s.gpu_mhz = Some(3000.0);
    s.gpu_watts = Some(250.0); s.gpu_fan_rpm = Some(9999.0);
    s.total_ram_mb = 32768; s.ram_free_mb = 17356;
    s.battery_percent = Some(70.0);
    s.charger_start = 70; s.charger_stop = 80;
    s.runtime_t = vec![40, 60, 85, 100];
    s.runtime_raw = vec![71, 115, 153, 255];
    s
}

struct OneMain {
    state: MainState,
    snap: TelemetrySnapshot,
    pal: Palette,
    audit: Audit,
    report_path: Option<std::path::PathBuf>,
    done: bool,
}

impl eframe::App for OneMain {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_pixels_per_point(self.audit.scale);
        self.pal.apply(ctx);
        let mut audit = std::mem::replace(&mut self.audit, Audit::default());
        audit.viewport = MAIN_SIZE;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(self.pal.bg)).show(ctx, |ui| {
            let mut canvas = Canvas::new(ui, &self.pal, &mut audit);
            paint_main(&mut canvas, &mut self.state, &self.snap, None);
        });
        self.audit = audit;
        if !self.done {
            self.done = true;
            let report = self.audit.finish();
            if let Some(p) = &self.report_path {
                let _ = std::fs::write(p, serde_json::to_string_pretty(&report).unwrap_or_default());
            }
            for err in &report.errors { crate::cli_println!("FAIL [{}] {}", report.case, err); }
            if report.errors.is_empty() {
                crate::cli_println!("AUDIT [{}] items={} 0 overlap 0 clip", report.case, report.items.len());
            }
        }
    }
}












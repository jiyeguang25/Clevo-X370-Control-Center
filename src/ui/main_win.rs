//! 主窗口（980×640 逻辑像素）：标题栏 + 3 页签 + 仪表盘/灯效/系统 + 底部状态胶囊；
//! 复用同一 Arc<Mutex<TelemetrySnapshot>>，深浅主题切换。
use std::os::windows::process::CommandExt;

use egui::{Align2, Pos2, Sense};

use crate::core::settings::Settings;
use crate::core::telemetry::TelemetrySnapshot;
use crate::core::worker::{WriteCommand, WriteKind, Worker};
use std::sync::Arc;
use crate::ui::audit::{Audit, AuditReport};
use crate::ui::canvas::Canvas;
use crate::ui::main_state::MainState;
use crate::ui::theme::{configure_fonts, Palette, R_BTN};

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
    c.text("main.title", 48.0, 12, 108, 28, "ClevoHelper", 17.0, p.text, false, Align2::LEFT_CENTER);
    let _ = c.chip("main.version", 158.0, 17, 46, 18, "v2.2.1", false, Some(p.accent_soft), Some(p.accent));
    c.text_tip("main.model", 208.0, 12, 140, 28, "X17 Pro Max", 12.0, p.muted, false,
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
    // 窗口控制：矢量线条绘制，不依赖字体符号
    let min_r = c.r(910.0, 14.0, 26.0, 26.0);
    let min_resp = c.ui.allocate_rect(min_r, Sense::click());
    if min_resp.hovered() { c.ui.painter().rect_filled(min_r, R_BTN, p.card_alt); }
    min_resp.clone().on_hover_text("最小化");
    c.line(Pos2::new(919.0, 27.0), Pos2::new(927.0, 27.0), if min_resp.hovered() { p.text } else { p.muted }, 1.4);
    if min_resp.clicked() { c.ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true)); }
    let close_r = c.r(940.0, 14.0, 26.0, 26.0);
    let close_resp = c.ui.allocate_rect(close_r, Sense::click());
    if close_resp.hovered() { c.ui.painter().rect_filled(close_r, R_BTN, p.card_alt); }
    close_resp.clone().on_hover_text("收进托盘 / 退出");
    let cc = close_r.center();
    let close_col = if close_resp.hovered() { p.bad } else { p.muted };
    c.line(Pos2::new(cc.x - 4.5, cc.y - 4.5), Pos2::new(cc.x + 4.5, cc.y + 4.5), close_col, 1.4);
    c.line(Pos2::new(cc.x - 4.5, cc.y + 4.5), Pos2::new(cc.x + 4.5, cc.y - 4.5), close_col, 1.4);
    if close_resp.clicked() { st.exit_requested = true; c.ui.ctx().request_repaint(); }

    // 3 页签：紧凑分段式导航（纯文字居中，选中态仅微亮底 + 底部 2px 强调条）
    let nav = c.r(16.0, 50.0, 948.0, 32.0);
    c.ui.painter().rect_filled(nav, 10.0, p.card);
    c.ui.painter().rect_stroke(nav, 10.0, egui::Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    let seg_w = (948.0 - 6.0) / 3.0;
    for (i, (id, label)) in ["main.tab.0", "main.tab.1", "main.tab.2"].iter()
        .zip(["仪表盘", "灯效与外设", "电池与系统"].iter()).enumerate() {
        let active = st.tab == i;
        let r = c.r(19.0 + i as f32 * seg_w, 53.0, seg_w, 26.0);
        let resp = c.ui.interact(r, c.ui.id().with(id), Sense::click());
        resp.clone().on_hover_text(match i {
            0 => "仪表盘：CPU/GPU 温度与负载、风扇曲线、亮度与电源模式",
            1 => "灯效与外设：键盘灯模式/取色、设备开关、硬件摘要",
            _ => "电池与系统：充电窗口、电池健康、系统开关、运维与关于",
        });
        if active {
            c.ui.painter().rect_filled(r, 7.0, p.card_alt);
            c.ui.painter().rect_filled(c.r(r.center().x - 26.0, r.max.y - 2.0, 52.0, 2.0), 1.0, p.accent);
        }
        let tc = if active || resp.hovered() { p.text } else { p.muted };
        c.text(&format!("{}.label", id), r.min.x, r.min.y, r.width(), r.height(),
            label, 12.5, tc, false, Align2::CENTER_CENTER);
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
    c.dot(Pos2::new(crate::ui::dash::LEFT_X + 14.0, 615.0), 3.5, dot);
    let raw = st.status_text.trim_start_matches(|ch: char| ch.is_whitespace() || ch == '\u{2713}' || ch == '\u{2715}');
    // 默认仅矢量状态点 + 简短结果词；完整文本与历史日志收进「展开」区
    let short = short_status(raw);
    c.text_tip("main.status.text", crate::ui::dash::LEFT_X + 24.0, 603, 330, 24, &short, 11.0,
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
        c.icon_cross(Pos2::new(crate::ui::dash::LEFT_X + 842.0, 615.0), 10.0, p.bad);
        c.text_tip("main.status.errcnt", crate::ui::dash::LEFT_X + 850.0, 603, 58, 24,
            &format!("{} 项失败", err_count), 10.0, p.bad, false, Align2::LEFT_CENTER,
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
            let col = if line.contains("写入失败") || line.contains("FAIL") || line.contains("失败") || line.contains("不一致") { p.bad }
                else if line.contains("读回一致") || line.contains("已就绪") || line.contains("已保存") { p.good } else { p.muted };
            c.text(&format!("main.log.{}", i), crate::ui::dash::LEFT_X + 12.0, 476.0 + i as f32 * 22.0,
                924.0, 20.0, line, 10.0, col, false, Align2::LEFT_CENTER);
        }
    }
}

/// 底栏只显示简短结果词；完整消息仍保留在 status_text / 展开日志中。
pub fn short_status(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() { return "已就绪".into(); }
    if s.contains("失败") || s.contains("FAIL") || s.contains("不一致") || s.contains("连续失败") {
        return "写入失败".into();
    }
    if s.contains("读回一致") || s.contains("读回校验") { return "读回一致".into(); }
    if s.contains("灯") && (s.contains("下发") || s.contains("注入") || s.contains("写入") || s.contains("镜像")
        || s.contains("模式") || s.contains("颜色") || s.contains("亮度") || s.contains("速度") || s.contains("预设")) {
        return "灯效已下发".into();
    }
    if s.contains("键盘灯") || s.contains("灯效") { return "灯效已就绪".into(); }
    if s.contains("已收进托盘") { return "已收进托盘".into(); }
    if s.contains("已复制") || s.contains("复制到剪贴板") { return "已复制".into(); }
    if s.contains("已是最新") { return "已是最新".into(); }
    if s.contains("诊断包") { return "诊断包已导出".into(); }
    if s.contains("配置导出") || s.contains("导出配置") { return "配置已导出".into(); }
    if s.contains("配置导入") || s.contains("导入配置") { return "配置已导入".into(); }
    if s.contains("外观") { return "外观已切换".into(); }
    if s.contains("风扇") { return "风扇已切换".into(); }
    if s.contains("电源模式") || s.contains("性能释放模式") { return "电源已切换".into(); }
    if s.contains("充电") || s.contains("旅途") { return "充电已设置".into(); }
    if s.contains("显卡模式") { return "显卡已暂存".into(); }
    if s.contains("触控板") || s.contains("FnLock") || s.contains("Win") || s.contains("数字键盘") { return "设备开关已更新".into(); }
    if s.contains("已保存") { return "设置已保存".into(); }
    if s.contains("已提交") || s.contains("已写入") || s.contains("已暂存") || s.contains("已恢复") { return "已提交".into(); }
    if s.contains("已启用") { return "已启用".into(); }
    if s.contains("已关闭") || s.contains("已卸载") || s.contains("已清空") { return "已关闭".into(); }
    if s.contains("已就绪") { return "已就绪".into(); }
    let cut = s.split(['：', '（', '·', '，', ',', '。']).next().unwrap_or(s).trim();
    crate::ui::theme::ellipsis_middle(cut, 10)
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

    #[test]
    fn short_status_keeps_result_words_concise() {
        use super::short_status;
        assert_eq!(short_status("电源模式 → 性能（AppSettings 读回一致）"), "读回一致");
        assert_eq!(short_status("led-mirror 已写入 AppSettings 镜像（灯无软件读回）"), "灯效已下发");
        assert_eq!(short_status("外观：浅色模式"), "外观已切换");
        assert_eq!(short_status("曲线写回读回不一致，已尝试交回 EC Auto"), "写入失败");
        assert_eq!(short_status("ClevoHelper v2.2.1 已就绪 · X370SN 守卫通过"), "已就绪");
        assert!(short_status("某条很长的未知状态消息：后面的细节不应进入底栏").chars().count() <= 10);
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
            dark, tab, dash_seg: if seg == 3 { 0 } else { seg.min(1) }, ..Default::default()
        };
        let mut snap = stress_snap();
        if seg == 3 {
            // 专项：t3=90°C/60% + 现在 94°C + 选中节点3 的气泡避让
            st.t3 = 90; st.d3 = 60;
            st.curve_selected = Some(2);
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






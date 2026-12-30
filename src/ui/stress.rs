//! --mock-stress 极值验证：注入 100°C / 9999 RPM / 100% / 120.5 W / 超长路径，
//! 在 100/125/150% DPI × 深浅主题 × 横竖排下做真实窗口截图与几何断言（0 重叠 / 0 裁切）。
use std::os::windows::process::CommandExt;

use std::path::PathBuf;
use std::process::Command;

use crate::core::telemetry::TelemetrySnapshot;
use crate::ui::audit::{Audit, AuditReport};
use crate::ui::mini::{paint, MiniLayout, MiniState};
use crate::ui::theme::{configure_fonts, Palette};

pub fn stress_snapshot() -> TelemetrySnapshot {
    let mut s = TelemetrySnapshot::stress();
    s.err = Some(r"C:\Users\[REDACTED-USER]\AppData\Local\ClevoHelper\logs\InsydeDCHU-AcpiBridge-DSM-CLV0001-diagnostics.log".into());
    s
}

/// 父进程：枚举全部组合，逐个启动子进程截图 + 审计，汇总结果。
pub fn run_parent(args: &[String]) -> i32 {
    let out = args.iter().position(|a| a == "--out")
        .and_then(|i| args.get(i + 1)).map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("artifacts/rust-stress"));
    std::fs::create_dir_all(&out).expect("创建截图目录失败");
    let exe = std::env::current_exe().expect("current_exe");
    let mut failures = 0usize;
    let mut total = 0usize;

    for &theme in &["dark", "light"] {
        for &layout in &["row", "column"] {
            for &scale_pct in &[100u32, 125, 150] {
                total += 1;
                let name = format!("mini-{}-{}-{}", theme, layout, scale_pct);
                let png = out.join(format!("{}.png", name));
                let report = out.join(format!("{}.json", name));
                let _ = std::fs::remove_file(&png);
                let _ = std::fs::remove_file(&report);
                let status = Command::new(&exe)
                    .args([
                        "--mock-stress-one",
                        "--theme", theme,
                        "--layout", layout,
                        "--scale", &scale_pct.to_string(),
                        "--screenshot", png.to_str().unwrap_or(""),
                        "--report", report.to_str().unwrap_or(""),
                    ])
                    .env("EFRAME_SCREENSHOT_TO", &png)
                    .creation_flags(crate::core::process::CREATE_NO_WINDOW)
                .env_remove("CLEVOHELPER_CLI_OUT")
                .status();
                let rep = std::fs::read_to_string(&report).ok()
                    .and_then(|t| serde_json::from_str::<AuditReport>(&t).ok());
                let exit_code = status.as_ref().ok().and_then(|s| s.code());
                let ok = status.map(|s| s.success()).unwrap_or(false)
                    && png.exists() && rep.as_ref().map(|r| r.pass).unwrap_or(false);
                if !ok {
                    failures += 1;
                    let errs = rep.map(|r| r.errors.join("; ")).unwrap_or_else(|| "无审计报告/截图".into());
                    crate::cli_println!("FAIL [{}] exit={:?} png={} {}", name, exit_code, png.exists(), errs);
                } else {
                    crate::cli_println!("RENDER {}.png  issues=0", name);
                }
            }
        }
    }
    if failures == 0 { crate::cli_println!("STRESS PASS ({} cases)", total); 0 } else { crate::cli_println!("STRESS FAIL {} / {}", failures, total); 1 }
}

fn arg_value(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1)).cloned()
}

/// 子进程：真实 eframe 窗口绘制一帧，写审计 JSON，由 eframe 保存 PNG 并退出。
pub fn run_one(args: &[String]) -> i32 {
    let theme = arg_value(args, "--theme").unwrap_or_else(|| "dark".into());
    let layout = match arg_value(args, "--layout").as_deref() {
        Some("column") => MiniLayout::Column,
        _ => MiniLayout::Row,
    };
    let scale: f32 = (arg_value(args, "--scale").unwrap_or_else(|| "100".into())
        .parse::<f32>().unwrap_or(100.0) / 100.0).clamp(0.5, 3.0);
    let report_path = arg_value(args, "--report").map(PathBuf::from);
    let name = format!("mini-{}-{}-{}", theme, if layout == MiniLayout::Row { "row" } else { "column" }, (scale * 100.0) as u32);
    let logical = layout.size();
    let physical = [logical[0] * scale, logical[1] * scale];
    let dark = theme != "light";
    let pal = if dark { Palette::dark() } else { Palette::light() };
    let case_name = name.clone();

    let mut opts = eframe::NativeOptions::default();
    opts.vsync = false;
    opts.viewport = egui::ViewportBuilder::default()
        .with_inner_size(physical)
        .with_resizable(false)
        .with_decorations(false)
        .with_position([40.0, 40.0]);

    let snap = stress_snapshot();
    let res = eframe::run_native(
        "ClevoHelper Stress",
        opts,
        Box::new(move |cc| {
            configure_fonts(&cc.egui_ctx);
            pal.apply(&cc.egui_ctx);
            cc.egui_ctx.set_pixels_per_point(scale);
            Ok(Box::new(OneCase {
                state: MiniState { layout, dark, ..Default::default() },
                snap: snap.clone(),
                pal: pal.clone(),
                audit: Audit::new(case_name.clone(), logical, scale),
                report_path: report_path.clone(),
                done: false,
            }))
        }),
    );
    if let Err(e) = res {
        crate::cli_println!("FAIL [{}] eframe: {}", name, e);
        return 1;
    }
    0
}

struct OneCase {
    state: MiniState,
    snap: TelemetrySnapshot,
    pal: Palette,
    audit: Audit,
    report_path: Option<PathBuf>,
    done: bool,
}

impl eframe::App for OneCase {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_pixels_per_point(self.audit.scale);
        self.pal.apply(ctx);
        let _ = paint(ctx, &mut self.state, &self.snap, &self.pal, &mut self.audit);
        if !self.done {
            self.done = true;
            let report = self.audit.finish();
            if let Some(p) = &self.report_path {
                let _ = std::fs::write(p, serde_json::to_string_pretty(&report).unwrap_or_default());
            }
            for err in &report.errors {
                crate::cli_println!("FAIL [{}] {}", report.case, err);
            }
            if report.errors.is_empty() {
                crate::cli_println!("AUDIT [{}] items={} 0 overlap 0 clip", report.case, report.items.len());
            }
        }
    }
}








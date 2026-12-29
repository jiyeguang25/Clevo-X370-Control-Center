mod core;
mod platform;
mod ui;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use core::dchu::Dchu;
use core::guard::ModelGuard;
use core::settings::Settings;
use core::smoother::Smoother;
use core::telemetry::{start_sampler, SharedSnapshot, TelemetrySnapshot};
use core::worker::Worker;

#[link(name = "user32")]
unsafe extern "system" {
    fn SetProcessDpiAwarenessContext(value: isize) -> i32;
}

fn find_dchu_dll() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("InsydeDCHU.dll"),
        PathBuf::from(r"C:\Users\yeguang\DSH\ClevoHelper\src\lib\InsydeDCHU.dll"),
        PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default())
            .join("ClevoHelper/lib/InsydeDCHU.dll"),
    ];
    candidates.iter().find(|p| p.exists()).cloned()
}

fn main() {
    unsafe { SetProcessDpiAwarenessContext(-4); } // PerMonitorV2
    let args: Vec<String> = std::env::args().skip(1).collect();
    let guard = ModelGuard::new(&args);
    println!("ClevoHelper Rust v{}", env!("CARGO_PKG_VERSION"));
    println!("GUARD allowed={} forced={} serial={}", guard.allowed, guard.forced, guard.serial);
    println!("GUARD reason={}", guard.reason);

    if args.iter().any(|a| a == "--mock-stress-main-one") {
        return std::process::exit(ui::main_win::run_stress_one(&args));
    }
    if args.iter().any(|a| a == "--mock-stress-main") {
        return std::process::exit(ui::main_win::run_stress_parent(&args));
    }
    if args.iter().any(|a| a == "--mock-stress-one") {
        return std::process::exit(ui::stress::run_one(&args));
    }
    if args.iter().any(|a| a == "--mock-stress") {
        return std::process::exit(ui::stress::run_parent(&args));
    }
    if args.iter().any(|a| a == "--self-test") {
        let mut fails = 0;
        fails += check("Settings defaults", Settings::default().mini_drawer == 1);
        fails += check("Smoother deadzone 1C", Smoother::new().smooth("t", 50.4, 1.0) == 50.4);
        fails += check("Guard ensure_write", guard.ensure_write().is_ok());
        if let Some(dll) = find_dchu_dll() {
            match Dchu::load(&dll, guard.clone()) {
                Ok(dchu) => {
                    let b13 = dchu.get_buffer(13, 256);
                    let app2 = dchu.read_app_settings(2, 0, 256);
                    fails += check("block13 len=256", b13.len() == 256);
                    fails += check("AppSettings page2 len=256", app2.len() == 256);
                    println!("B13 {}", hex(&b13));
                    println!("APP2 {}", hex(&app2));
                }
                Err(e) => { println!("FAIL Dchu load: {}", e); fails += 1; }
            }
        }
        println!("{}", if fails == 0 { "SELFTEST PASS".into() } else { format!("SELFTEST FAIL {}", fails) });
        std::process::exit(if fails == 0 { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--probe") {
        if let Some(dll) = find_dchu_dll() {
            if let Ok(dchu) = Dchu::load(&dll, guard.clone()) {
                let b13 = dchu.get_buffer(13, 256);
                let app2 = dchu.read_app_settings(2, 0, 256);
                println!("B13 {}", hex(&b13));
                println!("APP2 {}", hex(&app2));
            }
        }
        return;
    }
    // Phase 2 运行时：与主线程共享同一份遥测快照，绝不另开 DCHU 通道
    let settings_path = std::env::var_os("LOCALAPPDATA")
        .map(|p| std::path::PathBuf::from(p).join("ClevoHelper/settings.json"))
        .unwrap_or_else(|| std::path::PathBuf::from("settings.json"));
    let settings = Settings::load(&settings_path);
    let shared: SharedSnapshot = Arc::new(Mutex::new(TelemetrySnapshot::empty()));
    let dchu = find_dchu_dll().and_then(|p| Dchu::load(&p, guard.clone()).ok()).map(Arc::new);
    let stop = Arc::new(Mutex::new(false));
    if let Some(d) = dchu.clone() {
        start_sampler(d, shared.clone(), stop.clone(), false);
    }
    let layout = if settings.mini_layout == "column" { ui::mini::MiniLayout::Column } else { ui::mini::MiniLayout::Row };
    let mut opts = eframe::NativeOptions::default();
    opts.viewport = egui::ViewportBuilder::default()
        .with_title(ui::app::MINI_TITLE)
        .with_inner_size(layout.size())
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true);
    let app_settings = settings.clone();
    let shared_c = shared.clone();
    if let Err(e) = eframe::run_native(
        ui::app::MINI_TITLE,
        opts,
        Box::new(move |cc| {
            ui::app::configure_ctx(&cc.egui_ctx, &app_settings);
            Ok(Box::new(ui::app::MiniApp::new(shared_c, app_settings)))
        }),
    ) {
        println!("GUI 启动失败: {}", e);
    }
    *stop.lock().unwrap() = true;
    println!("用法: clevohelper [--self-test --readonly] [--probe] [--guard] [--mock-stress]");
}

fn check(name: &str, ok: bool) -> i32 {
    println!("{} {}", if ok { "PASS" } else { "FAIL" }, name);
    if ok { 0 } else { 1 }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02X}", b)).collect()
}

#[allow(dead_code)]
fn _phase1_unused(_: Arc<Dchu>, _: Worker, _: fn(&Path) -> Settings) {}

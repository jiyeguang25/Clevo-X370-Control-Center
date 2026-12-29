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

    if args.iter().any(|a| a == "--mock-stress") {
        println!("STRESS {:?}", TelemetrySnapshot::stress());
        return;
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
fn _phase1_unused(_: Arc<Dchu>, _: SharedSnapshot, _: Arc<Mutex<bool>>, _: Worker, _: fn(&Path) -> Settings, _: fn(Arc<Dchu>, SharedSnapshot, Arc<Mutex<bool>>, bool)) {
    let _ = start_sampler;
}

//! ClevoHelper v2.0 入口：PE 头声明为 GUI 子系统，Windows 不再创建控制台窗口。
//! CLI 验收模式按需 AttachConsole 恢复 stdout/stderr。

#![windows_subsystem = "windows"]

#[macro_use]
mod core;
mod platform;
mod ui;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use core::dchu::Dchu;
use core::guard::ModelGuard;
use core::settings::Settings;
use core::smoother::Smoother;
use core::telemetry::{start_sampler, SamplingGate, SharedSnapshot, TelemetrySnapshot};
use core::worker::Worker;

#[link(name = "user32")]
unsafe extern "system" {
    fn SetProcessDpiAwarenessContext(value: isize) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn FreeConsole() -> i32;
}

/// 内嵌原厂 DCHU DLL（仅动态加载，不引入第三方黑名单内核驱动）。
const EMBEDDED_DCHU: &[u8] = include_bytes!("../src/lib/InsydeDCHU.dll");

fn find_dchu_dll() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?;
    let dir = PathBuf::from(local).join("ClevoHelper/lib");
    let candidates = [
        PathBuf::from("InsydeDCHU.dll"),
        dir.join("InsydeDCHU.dll"),
    ];
    if let Some(p) = candidates.iter().find(|p| p.exists()) { return Some(p.clone()); }
    // 单文件 EXE 首次运行：释放内嵌 DLL 到用户目录
    let target = dir.join("InsydeDCHU.dll");
    if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&target, EMBEDDED_DCHU).is_ok() {
        return Some(target);
    }
    None
}

fn settings_path() -> PathBuf { core::settings::settings_path() }

fn install_panic_logger() {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {}\n", info);
        let path = std::env::var_os("LOCALAPPDATA")
            .map(|p| std::path::PathBuf::from(p).join(r"ClevoHelper\artifacts\panic.log"))
            .unwrap_or_else(|| std::path::PathBuf::from("panic.log"));
        if let Some(p) = path.parent() { let _ = std::fs::create_dir_all(p); }
        let _ = std::fs::write(&path, &msg);
        crate::cli_println!("{}", msg.trim_end());
    }));
}

fn main() {
    // NVIDIA 的 OpenGL 线程优化（threaded optimizations）在 Windows 上会让
    // egui_glow 的普通逐帧上传持续占用 CPU，并让驱动保留/放大缓冲与显存，
    // 严重时进程提交内存会涨到几十 GB。必须在创建任何 OpenGL 上下文之前设置。
    // 用户已显式配置时尊重用户设置。
    if std::env::var_os("__GL_THREADED_OPTIMIZATIONS").is_none() {
        std::env::set_var("__GL_THREADED_OPTIMIZATIONS", "0");
    }
    install_panic_logger();
    unsafe { SetProcessDpiAwarenessContext(-4); } // PerMonitorV2
    let args: Vec<String> = std::env::args().skip(1).collect();
    let is_cli = args.iter().any(|a| a.starts_with("--"))
        && !args.iter().any(|a| matches!(a.as_str(), "--tray" | "--hotkeys" | "--mini-only" | "--mock-stress-live"));
    if is_cli { core::process::attach_cli(); }
    for a in &args {
        if a.starts_with("--") && !is_known_flag(a) {
            crate::cli_println!("WARN 未知参数 {}（已忽略）", a);
        }
    }
    if args.iter().any(|a| a == "--apply") && !args.iter().any(|a| a == "--functional-test") {
        crate::cli_println!("WARN --apply 仅在 --functional-test 下生效，已忽略写操作");
    }
    let guard = ModelGuard::new(&args);
    crate::cli_println!("ClevoHelper Rust v{}", env!("CARGO_PKG_VERSION"));
    crate::cli_println!("GUARD allowed={} forced={} serial={}", guard.allowed, guard.forced, mask_serial(&guard.serial));
    crate::cli_println!("GUARD reason={}", core::os::redact_text(&guard.reason, &guard.serial));

    if args.iter().any(|a| a == "--guard") {
        crate::cli_println!("GUARD-CHECK {}", if guard.allowed { "PASS" } else { "BLOCKED" });
        std::process::exit(if guard.allowed { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--mock-stress-main-one") {
        std::process::exit(ui::main_win::run_stress_one(&args));
    }
    if args.iter().any(|a| a == "--mock-stress-main") {
        std::process::exit(ui::main_win::run_stress_parent(&args));
    }
    if args.iter().any(|a| a == "--mock-stress-one") {
        std::process::exit(ui::stress::run_one(&args));
    }
    if args.iter().any(|a| a == "--mock-stress") {
        std::process::exit(ui::stress::run_parent(&args));
    }
    if args.iter().any(|a| a == "--self-test") {
        let mut fails = 0;
        fails += check("Settings defaults", Settings::default().mini_drawer == 1);
        let mut sm = Smoother::new();
        sm.smooth("t", 50.0, 1.0);
        fails += check("Smoother deadzone 1C", sm.smooth("t", 50.4, 1.0) == 50.0);
        fails += check("Guard ensure_write", guard.ensure_write().is_ok());
        fails += check("Embedded DCHU DLL", EMBEDDED_DCHU.len() > 1024);
        fails += check("Curve frame 256B", core::protocol::build_curve_frame(60, 45, 85, 60).len() == 256);
        fails += check("Duty roundtrip", core::protocol::duty_raw_to_pct(core::protocol::duty_pct_to_raw(45)) == 45);
        fails += check("Redact email", core::os::redact_text("a@outlook.com", "").contains("[REDACTED-MAIL]"));
        if let Some(dll) = find_dchu_dll() {
            match Dchu::load(&dll, guard.clone()) {
                Ok(dchu) => {
                    let b13 = dchu.get_buffer(13, 256);
                    let app2 = dchu.read_app_settings(2, 0, 256);
                    fails += check("block13 len=256", b13.len() == 256);
                    fails += check("AppSettings page2 len=256", app2.len() == 256);
                    crate::cli_println!("B13 {}", hex(&b13));
                    crate::cli_println!("APP2 {}", hex(&app2));
                }
                Err(e) => { crate::cli_println!("FAIL Dchu load: {}", e); fails += 1; }
            }
        }
        crate::cli_println!("{}", if fails == 0 { "SELFTEST PASS".into() } else { format!("SELFTEST FAIL {}", fails) });
        std::process::exit(if fails == 0 { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--probe") {
        if let Some(dll) = find_dchu_dll() {
            if let Ok(dchu) = Dchu::load(&dll, guard.clone()) {
                crate::cli_println!("B13 {}", hex(&dchu.get_buffer(13, 256)));
                crate::cli_println!("APP2 {}", hex(&dchu.read_app_settings(2, 0, 256)));
            }
        }
        return;
    }
    if args.iter().any(|a| a == "--dump-snapshot") {
        if let Some(dll) = find_dchu_dll() {
            if let Ok(dchu) = Dchu::load(&dll, guard.clone()) {
                let mut pdh = core::pdh::PdhCounters::open();
                let nvml = core::nvml::Nvml::open();
                let health = core::os::battery_health();
                // 预热 PDH 两个周期
                let _ = pdh.as_mut().map(|p| p.sample(2200.0));
                let _ = pdh.as_mut().map(|p| p.sample(2200.0));
                let s = core::telemetry::sample_snapshot_for_diag(&dchu, &mut pdh, nvml.as_ref(), health);
                crate::cli_println!("version={} guard_allowed={} forced={}",
                    env!("CARGO_PKG_VERSION"), guard.allowed, guard.forced);
                crate::cli_println!("cpuT={:?} cpuM={:?} cpuU={:?} cpuW={:?} gpuM={:?} gpuW={:?}",
                    s.cpu_temp, s.cpu_mhz, s.cpu_util, s.cpu_watts, s.gpu_mhz, s.gpu_watts);
                let doc = serde_json::json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "guard_allowed": guard.allowed,
                    "guard_forced": guard.forced,
                    "snapshot": s,
                });
                crate::cli_println!("{}", serde_json::to_string_pretty(&doc).unwrap_or_default());

            }
        }
        return;
    }

    if args.iter().any(|a| a == "--functional-test") {
        // 跨进程写互斥：防止多个验收进程并发写 EC/DCHU
        let _writer_lock = platform::instance::SingleInstance::acquire(r"Local\ClevoHelper.FuncTest");
        if _writer_lock.is_none() {
            crate::cli_println!("FAIL 已有 functional-test 正在写硬件，拒绝并发执行");
            std::process::exit(1);
        }
        if let Some(dll) = find_dchu_dll() {
            if let Ok(dchu) = Dchu::load(&dll, guard.clone()) {
                std::process::exit(core::selftest::run(Arc::new(dchu), args.iter().any(|a| a == "--apply")));
            }
        }
        crate::cli_println!("FAIL 无法加载 DCHU DLL");
        std::process::exit(1);
    }

    let single = platform::instance::SingleInstance::acquire(r"Local\ClevoHelper.Panel.Rust");
    if single.is_none() {
        crate::cli_println!("ClevoHelper 已在运行");
        return;
    }
    let mut settings = Settings::load(&settings_path());
    let shared: SharedSnapshot = Arc::new(Mutex::new(TelemetrySnapshot::empty()));
    let dchu = find_dchu_dll().and_then(|p| Dchu::load(&p, guard.clone()).ok()).map(Arc::new);
    let stop = Arc::new(Mutex::new(false));
    let is_mini_only = args.iter().any(|a| a == "--mini-only");
    let is_smoke = args.iter().any(|a| a == "--smoke");
    let start_hidden = args.iter().any(|a| a == "--tray");
    let main_initial = !is_mini_only && !start_hidden && !is_smoke;
    let mini_initial = if is_smoke { false } else if is_mini_only { true } else { settings.mini_window != 0 };
    let sampling = Arc::new(SamplingGate::new(main_initial, mini_initial));
    if let Some(d) = dchu.clone() {
        start_sampler(d, shared.clone(), stop.clone(), sampling.clone(),
            args.iter().any(|a| a == "--mock-stress-live"));
    }
    let worker = dchu.map(|d| Arc::new(Worker::start(d)));
    *ui::main_win::UI_WORKER.lock().unwrap() = worker.clone();

    if args.iter().any(|a| a == "--smoke") {
        let tray_ok = platform::tray::TrayHost::build().is_ok();
        let hotkey_ok = platform::hotkeys::GlobalHotkeys::install().is_ok();
        let dchu_ok = worker.is_some();
        crate::cli_println!("SMOKE guard={} tray={} hotkeys={} dchu={}",
            guard.allowed, tray_ok, hotkey_ok, dchu_ok);
        *stop.lock().unwrap() = true;
        sampling.wake();
        drop(worker);
        let ok = guard.allowed && tray_ok && dchu_ok;
        crate::cli_println!("{}", if ok { "PHASE4 SMOKE PASS" } else { "PHASE4 SMOKE FAIL" });
        std::process::exit(if ok { 0 } else { 1 });
    }

    // 双击启动 GUI 时立刻释放 Windows 分配的控制台：关闭终端不会连带关闭面板
    unsafe { FreeConsole(); }

    if args.iter().any(|a| a == "--mini-only") {
        let layout = if settings.mini_layout == "column" { ui::mini::MiniLayout::Column } else { ui::mini::MiniLayout::Row };
        let (ico_rgba, ico_w, ico_h) = ui::assets::app_icon_rgba_sized(64);
        let mut opts = eframe::NativeOptions::default();
        opts.viewport = egui::ViewportBuilder::default()
            .with_icon(egui::IconData { rgba: ico_rgba, width: ico_w, height: ico_h })
            .with_title(ui::app::MINI_TITLE)
            .with_inner_size(layout.size())
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true);
        let app_settings = settings.clone();
        let shared_c = shared.clone();
        let sampling_c = sampling.clone();
        let _ = eframe::run_native(ui::app::MINI_TITLE, opts, Box::new(move |cc| {
            ui::app::configure_ctx(&cc.egui_ctx, &app_settings);
            Ok(Box::new(ui::app::MiniApp::new(shared_c, app_settings, sampling_c)))
        }));
    } else {
        // 开机早期 explorer 托盘可能尚未就绪：重试 3 次并如实记录失败原因
        let mut tray_err = String::new();
        let mut tray = None;
        for attempt in 0..3 {
            match platform::tray::TrayHost::build() {
                Ok(t) => { tray = Some(t); break; }
                Err(e) => {
                    tray_err = format!("attempt {}: {}", attempt + 1, e);
                    std::thread::sleep(std::time::Duration::from_millis(400));
                }
            }
        }
        if tray.is_none() {
            let dir = std::env::var_os("LOCALAPPDATA")
                .map(|p| std::path::PathBuf::from(p).join(r"ClevoHelper\artifacts"))
                .unwrap_or_else(|| std::path::PathBuf::from("artifacts"));
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("tray-error.log"), &tray_err);
        }
        // 热键由 RuntimeApp 按系统页「全局热键」开关动态安装/卸载（--hotkeys 作为默认开启提示）
        if args.iter().any(|a| a == "--hotkeys") {
            settings.hotkeys = serde_json::json!({ "Enabled": 1 });
        }
        let (hk, hk_rx) = (None, None);
        let (ico_rgba, ico_w, ico_h) = ui::assets::app_icon_rgba_sized(64);
        let mut opts = eframe::NativeOptions::default();
        opts.viewport = egui::ViewportBuilder::default()
            .with_icon(egui::IconData { rgba: ico_rgba, width: ico_w, height: ico_h })
            .with_title("ClevoHelper")
            .with_inner_size(ui::main_win::MAIN_SIZE)
            .with_resizable(false)
            .with_decorations(false);  // 单层自绘顶栏，消除双标题栏
        let state = ui::main_state::MainState::from_settings(&settings);
        let mini_state = ui::mini::MiniState {
            layout: if settings.mini_layout == "column" { ui::mini::MiniLayout::Column } else { ui::mini::MiniLayout::Row },
            opacity_pct: settings.mini_opacity,
            topmost: settings.mini_topmost != 0,
            fullscreen_only: settings.mini_fullscreen_only != 0,
            dark: settings.theme == "dark",
            exit: false,
        };
        let mini_screen = core::os::primary_screen_size();
        let mini_size = mini_state.layout.size();
        let initial_mini_pos = match settings.mini_pos_x.zip(settings.mini_pos_y) {
            Some((x, y)) => ui::mini::clamp_mini_pos([x, y], mini_size, mini_screen),
            None => ui::mini::default_mini_pos(mini_size, mini_screen),
        };
        let mini_pos = Arc::new(Mutex::new(Some(initial_mini_pos)));
        let watcher = worker.as_ref().map(|w| core::watcher::WatcherEngine::new(w.sender()));
        let mini_initially_open = settings.mini_window != 0;
        let initial_dark = settings.theme == "dark";
        let app = ui::runtime::RuntimeApp {
            shared,
            main_state: Arc::new(Mutex::new(state)),
            mini_state: Arc::new(Mutex::new(mini_state)),
            settings,
            tray,
            worker,
            _hotkeys: hk,
            hotkey_rx: hk_rx,
            watcher,
            mini_open: Arc::new(Mutex::new(mini_initially_open)),
            started_at: std::time::Instant::now(),
            last_write_at: None,
            last_settings_save_at: None,
            last_activity_at: None,
            last_on_ac: None,
            last_dark: Some(initial_dark),
            sampling: sampling.clone(),
            main_visible: !start_hidden,
            mini_last_style: Arc::new(Mutex::new(None)),
            mini_last_vis: Arc::new(Mutex::new(false)),
            mini_last_layout: Arc::new(Mutex::new(None)),
            mini_builder: Arc::new(Mutex::new(None)),
            last_settings_sig: 0,
            led_injected: false,
            last_tick: std::time::Instant::now(),
            led_sig: 0,
            mini_pos,
            last_led_inject_at: None,
            start_hidden,
            stop: stop.clone(),
            resume_inject_at: None,
            last_tray_sync: None,
        };
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            eframe::run_native("ClevoHelper", opts, Box::new(move |cc| {
                ui::main_win::configure_main_ctx(&cc.egui_ctx, &app.settings);
                Ok(Box::new(app))
            }))
        }));
        if res.is_err() {
            crate::cli_println!("PANIC 已写入 artifacts/panic.log，主循环安全退出");
            std::process::exit(2);
        }
    }
    *stop.lock().unwrap() = true;
    sampling.wake();
    crate::cli_println!("用法: clevohelper [--self-test --readonly] [--probe] [--dump-snapshot] [--guard] [--smoke] [--functional-test --apply] [--mock-stress] [--mock-stress-main] [--hotkeys] [--mini-only] [(--tray)]");
}

fn check(name: &str, ok: bool) -> i32 {
    crate::cli_println!("{} {}", if ok { "PASS" } else { "FAIL" }, name);
    if ok { 0 } else { 1 }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02X}", b)).collect()
}

fn is_known_flag(a: &str) -> bool {
    matches!(a,
        "--tray" | "--hotkeys" | "--mini-only" | "--mock-stress-live"
        | "--mock-stress-main-one" | "--mock-stress-main" | "--mock-stress-one" | "--mock-stress"
        | "--self-test" | "--readonly" | "--probe" | "--dump-snapshot" | "--functional-test"
        | "--apply" | "--force-write" | "--force-write=1" | "--smoke" | "--guard"
        | "--out" | "--theme" | "--tab" | "--seg" | "--scale" | "--screenshot" | "--report")
}

/// CLI 输出序列号掩码（保留前 6 字符用于机型辨识，其余脱敏）
fn mask_serial(s: &str) -> String {
    if s.chars().count() > 6 {
        format!("{}…[REDACTED]", s.chars().take(6).collect::<String>())
    } else if s.is_empty() { "--".into() } else { "[REDACTED]".into() }
}

#[cfg(test)]
mod tests {
    use super::{is_known_flag, mask_serial};

    #[test]
    fn cli_mask_serial_hides_suffix() {
        assert_eq!(mask_serial("NKX370SNVG0000003C00530"), "NKX370…[REDACTED]");
        assert_eq!(mask_serial(""), "--");
        assert_eq!(mask_serial("ABC"), "[REDACTED]");
        assert_eq!(mask_serial("中文序列号很长"), "中文序列号很…[REDACTED]");
    }

    #[test]
    fn cli_flags_cover_all_scripts() {
        for f in ["--self-test", "--smoke", "--probe", "--dump-snapshot",
            "--mock-stress", "--mock-stress-main", "--functional-test", "--apply",
            "--force-write", "--tray", "--hotkeys", "--mini-only", "--out", "--scale"] {
            assert!(is_known_flag(f), "缺少已知参数 {}", f);
        }
        assert!(!is_known_flag("--unknown-flag"));
    }
}

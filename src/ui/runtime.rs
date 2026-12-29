//! 运行时组合根：主窗口 + 共享快照托盘小窗 + 托盘/热键/Watcher/串行写队列。

use std::sync::{Arc, Mutex};
use egui::ViewportId;
use std::time::Instant;

use crate::core::settings::Settings;
use crate::core::telemetry::SharedSnapshot;
use crate::core::worker::{WriteCommand, WriteKind, Worker};
use crate::core::watcher::WatcherEngine;
use crate::platform::hotkeys::GlobalHotkeys;
use crate::platform::tray::{TrayAction, TrayHost};
use crate::platform::win32::apply_window_style;
use crate::ui::audit::Audit;
use crate::ui::canvas::Canvas;
use crate::ui::main_state::MainState;
use crate::ui::main_win::{paint_main, MAIN_SIZE};
use crate::ui::mini::{paint as paint_mini, MiniState};
use crate::ui::theme::Palette;

pub struct RuntimeApp {
    pub shared: SharedSnapshot,
    pub main_state: Arc<Mutex<MainState>>,
    pub mini_state: Arc<Mutex<MiniState>>,
    pub settings: Settings,
    pub tray: Option<TrayHost>,
    pub worker: Option<Arc<Worker>>,
    pub hotkeys: Option<GlobalHotkeys>,
    pub hotkey_rx: Option<crossbeam_channel::Receiver<TrayAction>>,
    pub watcher: Option<WatcherEngine>,
    pub mini_open: bool,
    pub started_at: std::time::Instant,
    pub last_write_at: Option<Instant>,
    pub last_settings_sig: u64,
}

impl RuntimeApp {
    pub fn handle_action(&mut self, action: TrayAction, ctx: &egui::Context) {
        match action {
            TrayAction::ShowMini => { self.mini_open = true; }
            TrayAction::ShowMain => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            TrayAction::Power(mode) => {
                let mut st = self.main_state.lock().unwrap();
                st.power_mode = mode;
                st.log(format!("电源模式：{}", ["安静", "性能", "均衡", "省电"][(mode as usize).clamp(0, 3)]));
                let _ = self.worker.as_ref().map(|w| w.enqueue(WriteCommand {
                    kind: WriteKind::Power, mode, frame: Vec::new(), label: "tray-power".into(),
                }));
            }
            TrayAction::Gpu(mode) => {
                let mut st = self.main_state.lock().unwrap();
                st.gpu_mode = mode;
                st.log("显卡模式已暂存（需重启生效，不会自动重启）");
                let vendor = match mode { 0 => 1, 1 => 2, _ => 4 };
                let _ = self.worker.as_ref().map(|w| w.enqueue(WriteCommand {
                    kind: WriteKind::Gpu, mode: vendor, frame: Vec::new(), label: "tray-gpu".into(),
                }));
            }
            TrayAction::RepairDriver => {
                self.main_state.lock().unwrap().log("请以管理员运行 Install-DchuDriver.ps1 -Apply repair AcpiBridge");
            }
            TrayAction::Exit => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                std::process::exit(0);
            }
        }
    }
}

impl eframe::App for RuntimeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut actions = Vec::new();
        if let Some(tray) = &self.tray { actions.extend(tray.poll()); }
        if let Some(rx) = &self.hotkey_rx {
            while let Ok(a) = rx.try_recv() { actions.push(a); }
        }
        for a in actions { self.handle_action(a, ctx); }

        let snap = self.shared.lock().unwrap().clone();
        if let Some(w) = &mut self.watcher {
            w.tick(self.settings.watcher_engine != 0, &snap, &self.settings.watchers);
        }
        {
            let mut st = self.main_state.lock().unwrap();
            st.sync_from_snapshot(&snap);
            st.runtime_sec = self.started_at.elapsed().as_secs();
            // 2 秒白亮测试闪烁结束后自动还原原灯效（发真实 HID 帧 + 镜像）
            let mut restore_led = None;
            if let Some(until) = st.test_blink_until {
                if Instant::now() >= until {
                    st.test_blink_until = None;
                    restore_led = Some((st.led_reports(st.led_rgb), st.led_mirror_frame(&[])));
                    st.log("测试闪烁结束，已自动还原键灯");
                }
            }
            if let Some((reports, mirror)) = restore_led {
                if let Some(w) = &self.worker {
                    let _ = w.enqueue(WriteCommand { kind: WriteKind::Led, mode: 0, frame: reports, label: "led-restore".into() });
                    let _ = w.enqueue(WriteCommand { kind: WriteKind::LedMirror, mode: 0, frame: mirror, label: "led-mirror".into() });
                }
            }
            if let Some(w) = &self.worker {
                if let Some(last) = w.last_write.lock().unwrap().as_ref() {
                    if self.last_write_at.map(|t| last.at > t).unwrap_or(true) {
                        self.last_write_at = Some(last.at);
                        st.log(if last.ok { last.message.clone() } else { format!("写入失败：{}", last.message) });
                    }
                }
            }
        }
        let dark = self.main_state.lock().unwrap().dark;
        // 设置持久化（主题/开关/小窗布局与透明度）
        {
            let st = self.main_state.lock().unwrap();
            let ms = self.mini_state.lock().unwrap();
            let sig = st.dark as u64
                | (st.sys_toggles.iter().enumerate().fold(0u64, |a, (i, &v)| a | ((v as u64) << (i + 1))))
                | ((ms.opacity_pct as u64) << 12)
                | ((ms.topmost as u64) << 22)
                | ((ms.fullscreen_only as u64) << 23)
                | (((ms.layout == crate::ui::mini::MiniLayout::Column) as u64) << 24);
            if sig != self.last_settings_sig {
                self.last_settings_sig = sig;
                self.settings.theme = if st.dark { "dark" } else { "light" }.into();
                self.settings.mini_opacity = ms.opacity_pct;
                self.settings.mini_topmost = ms.topmost as i32;
                self.settings.mini_fullscreen_only = ms.fullscreen_only as i32;
                self.settings.mini_layout = if ms.layout == crate::ui::mini::MiniLayout::Column { "column" } else { "row" }.into();
                self.settings.watcher_engine = st.sys_toggles[8] as i32;
                let path = std::env::var_os("LOCALAPPDATA")
                    .map(|p| std::path::PathBuf::from(p).join("ClevoHelper/settings.json"))
                    .unwrap_or_else(|| std::path::PathBuf::from("settings.json"));
                let _ = self.settings.save(&path);
            }
        }
        let pal = if dark { Palette::dark() } else { Palette::light() };
        pal.apply(ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(pal.bg))
            .show(ctx, |ui| {
                let mut audit = Audit::new("runtime-main", MAIN_SIZE, ctx.pixels_per_point());
                let mut canvas = Canvas::new(ui, &pal, &mut audit);
                paint_main(&mut canvas, &mut self.main_state.lock().unwrap(), &snap, self.worker.as_ref());
            });

        if self.mini_open {
            let shared = self.shared.clone();
            let mini_state = self.mini_state.clone();
            let layout = self.mini_state.lock().unwrap().layout;
            let pal_c = pal.clone();
            let mut builder = egui::ViewportBuilder::default()
                .with_title(crate::ui::app::MINI_TITLE)
                .with_inner_size(layout.size())
                .with_resizable(false)
                .with_decorations(false)
                .with_transparent(true);
            if self.mini_state.lock().unwrap().topmost {
                builder = builder.with_always_on_top();
            }
            ctx.show_viewport_deferred(ViewportId::from_hash_of("clevo-mini"), builder,
                move |vctx, _class| {
                    pal_c.apply(vctx);
                    let snap = shared.lock().unwrap().clone();
                    let mut st = mini_state.lock().unwrap();
                    let mut audit = Audit::new("runtime-mini", st.layout.size(), vctx.pixels_per_point());
                    let out = paint_mini(vctx, &mut st, &snap, &pal_c, &mut audit);
                    if out.exit_clicked {
                        vctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    }
                    let op = st.opacity_pct;
                    let top = st.topmost;
                    apply_window_style(crate::ui::app::MINI_TITLE, op, top);
                    vctx.request_repaint_after(std::time::Duration::from_millis(250));
                });
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

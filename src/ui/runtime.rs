//! 运行时组合根：主窗口 + 共享快照托盘小窗 + 托盘/热键/Watcher/串行写队列。

use std::sync::{Arc, Mutex};
use egui::ViewportId;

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
                let _ = self.worker.as_ref().map(|w| w.enqueue(WriteCommand {
                    kind: WriteKind::Gpu, mode, frame: Vec::new(), label: "tray-gpu".into(),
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
            st.power_mode = snap.power_mode;
            st.runtime_sec = self.started_at.elapsed().as_secs();
            if let Some(w) = &self.worker {
                if let Some(last) = w.last_write.lock().unwrap().as_ref() {
                    if !last.ok { st.log(format!("写入失败：{}", last.message)); }
                }
            }
        }
        let dark = self.main_state.lock().unwrap().dark;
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


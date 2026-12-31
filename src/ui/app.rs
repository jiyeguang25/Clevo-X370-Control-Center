//! 运行时托盘监控小窗（与主线程共享同一 Arc<Mutex<TelemetrySnapshot>>）。

use std::sync::Arc;

use crate::core::settings::Settings;
use crate::core::telemetry::{SamplingGate, SharedSnapshot};
use crate::platform::win32::{apply_window_style, foreground_is_fullscreen};
use crate::ui::audit::Audit;
use crate::ui::mini::{paint, MiniLayout, MiniState};
use crate::ui::theme::{configure_fonts, Palette};

pub const MINI_TITLE: &str = "ClevoHelper 性能监控";

pub struct MiniApp {
    shared: SharedSnapshot,
    state: MiniState,

    last_opacity: i32,
    last_topmost: bool,
    last_visible: bool,
    last_layout: MiniLayout,
    sampling: Arc<SamplingGate>,
}

impl MiniApp {
    pub fn new(shared: SharedSnapshot, settings: Settings, sampling: Arc<SamplingGate>) -> Self {
        let state = MiniState {
            layout: if settings.mini_layout == "column" { crate::ui::mini::MiniLayout::Column } else { crate::ui::mini::MiniLayout::Row },
            opacity_pct: settings.mini_opacity,
            topmost: settings.mini_topmost != 0,
            fullscreen_only: settings.mini_fullscreen_only != 0,
            dark: settings.theme == "dark",
            exit: false,
        };
        let last_opacity = state.opacity_pct;
        let last_topmost = state.topmost;
        let last_layout = state.layout;
        Self { shared, state, last_opacity, last_topmost, last_visible: true, last_layout, sampling }
    }
}

impl eframe::App for MiniApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 「仅全屏」：仅当前景为全屏游戏时显示，且只在状态变化时发送命令
        let visible = if self.state.exit {
            false
        } else if self.state.fullscreen_only {
            foreground_is_fullscreen()
        } else {
            true
        };
        if visible != self.last_visible {
            self.last_visible = visible;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(visible));
        }
        self.sampling.set_mini(visible);
        if visible {
            let pal = if self.state.dark { Palette::dark() } else { Palette::light() };
            let snap = self.shared.lock().unwrap().clone();
            let mut audit = Audit::runtime("runtime-mini", self.state.layout.size(), ctx.pixels_per_point());
            let outcome = paint(ctx, &mut self.state, &snap, &pal, &mut audit);
            if outcome.exit_clicked || self.state.exit {
                self.state.exit = true;
                self.sampling.set_mini(false);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if self.state.layout != self.last_layout {
                let old_layout = self.last_layout;
                self.last_layout = self.state.layout;
                let screen = crate::core::os::primary_screen_size();
                let old_size = old_layout.size();
                let new_size = self.state.layout.size();
                let cur = ctx.input(|i| i.viewport().inner_rect.or(i.viewport().outer_rect).map(|r| [r.min.x, r.min.y]))
                    .unwrap_or_else(|| crate::ui::mini::default_mini_pos(old_size, screen));
                let new_pos = crate::ui::mini::reposition_after_layout(cur, old_size, new_size, screen);
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(new_pos.into()));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(new_size.into()));
            }
            if self.state.opacity_pct != self.last_opacity || self.state.topmost != self.last_topmost {
                self.last_opacity = self.state.opacity_pct;
                self.last_topmost = self.state.topmost;
                apply_window_style(MINI_TITLE, self.last_opacity, self.last_topmost);
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(400));
    }
}

pub fn configure_ctx(ctx: &egui::Context, settings: &Settings) {
    configure_fonts(ctx);
    let pal = if settings.theme == "dark" { Palette::dark() } else { Palette::light() };
    pal.apply(ctx);
}



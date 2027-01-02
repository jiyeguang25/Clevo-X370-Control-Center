//! 运行时组合根：主窗口 + 共享快照托盘小窗 + 托盘/热键/Watcher/串行写队列。

use std::sync::{Arc, Mutex};
use egui::ViewportId;
use std::time::Instant;

use crate::core::settings::Settings;
use crate::core::telemetry::{SamplingGate, SharedSnapshot};
use crate::core::worker::{WriteCommand, WriteKind, Worker};
use crate::core::watcher::WatcherEngine;
use crate::platform::hotkeys::GlobalHotkeys;
use crate::platform::tray::{TrayAction, TrayHost};
use crate::platform::win32::{apply_window_style, foreground_is_fullscreen};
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
    pub _hotkeys: Option<GlobalHotkeys>,
    pub hotkey_rx: Option<crossbeam_channel::Receiver<TrayAction>>,
    pub watcher: Option<WatcherEngine>,
    pub mini_open: Arc<Mutex<bool>>,
    pub started_at: std::time::Instant,
    pub last_write_at: Option<Instant>,
    pub last_settings_save_at: Option<Instant>,
    pub last_activity_at: Option<Instant>,
    pub last_on_ac: Option<bool>,
    pub last_dark: Option<bool>,
    pub sampling: Arc<SamplingGate>,
    pub main_visible: bool,
    pub mini_last_style: Arc<Mutex<Option<(i32, bool, bool)>>>,
    pub mini_last_vis: Arc<Mutex<bool>>,
    pub mini_last_layout: Arc<Mutex<Option<crate::ui::mini::MiniLayout>>>,
    pub mini_builder: Arc<Mutex<Option<egui::ViewportBuilder>>>,
    pub last_settings_sig: u64,
    pub led_injected: bool,
    pub last_tick: Instant,
    pub led_sig: u64,
    pub mini_pos: Arc<Mutex<Option<[f32; 2]>>>,
    pub last_led_inject_at: Option<Instant>,
    pub start_hidden: bool,
    pub stop: Arc<Mutex<bool>>,
    pub resume_inject_at: Option<Instant>,
    pub last_tray_sync: Option<(i32, bool, bool)>,
}

impl RuntimeApp {
    /// 把当前灯效配置注入真实 HID + 完整 page2 镜像（v1.1 启动/S3 唤醒重注入）
    pub fn inject_led(&mut self, source: &str) {
        self.last_led_inject_at = Some(Instant::now());
        let st = self.main_state.lock().unwrap();
        let reports = st.led_reports(st.led_rgb);
        let mirror = st.led_mirror_frame(&[]);
        if let Some(w) = &self.worker {
            let _ = w.enqueue(WriteCommand { kind: WriteKind::Led, mode: 0, frame: reports, label: "led-inject".into() });
            let _ = w.enqueue(WriteCommand { kind: WriteKind::LedMirror, mode: 0, frame: mirror, label: "led-mirror".into() });
        }
        drop(st);
        let mut st = self.main_state.lock().unwrap();
        let (mode, bright, speed) = (
            ["关闭", "静态", "波动", "呼吸", "循环"][st.led_mode.clamp(0, 4) as usize],
            st.led_bright + 1, st.led_speed + 1,
        );
        st.log(format!("键盘灯已注入：{} · 亮度{} · 速度{}（来源={}）· 断电/睡眠唤醒自动重注入",
            mode, bright, speed, source));
    }

    /// 决定启动时注入哪套配置：settings.json → EC page2 镜像（彩虹判据）→ 不动
    pub fn resolve_led_config(&mut self, snap_mirror: &[u8]) -> bool {
        if let Some(cfg) = &self.settings.led {
            if ["off", "static", "wave", "breath", "cycle"].contains(&cfg.mode.as_str()) {
                self.main_state.lock().unwrap().apply_led_config(cfg);
                return true;
            }
        }
        if let Some(m) = crate::core::protocol::led_mode_from_mirror(snap_mirror) {
            if ["off", "static", "wave", "breath", "cycle"].contains(&m.mode.as_str()) {
                let offered = ["off", "static", "wave", "breath", "cycle"].iter().position(|&x| x == m.mode).unwrap_or(2);
                let rainbow = matches!(m.mode.as_str(), "static" | "wave" | "breath")
                    && m.rgb == [0, 0, 0];
                let cfg = crate::core::settings::LedConfig {
                    mode: m.mode,
                    color: if rainbow { 0 } else { -2 },
                    rainbow,
                    use_custom: !rainbow,
                    r: m.rgb[0], g: m.rgb[1], b: m.rgb[2],
                    bright: ((m.bright / 4).clamp(0, 2)),
                    speed: ((m.speed / 4).clamp(0, 2)),
                    dir: 0,
                };
                self.main_state.lock().unwrap().apply_led_config(&cfg);
                self.settings.led = Some(cfg);
                let _ = offered;
                return true;
            }
        }
        false
    }

    pub fn handle_action(&mut self, action: TrayAction, ctx: &egui::Context) {
        match action {
            TrayAction::ShowMini => {
                *self.mini_open.lock().unwrap() = true;
                self.sampling.set_mini(true);
                self.main_state.lock().unwrap().sys_toggles[2] = true;
            }
            TrayAction::ShowMain => {
                self.main_visible = true;
                self.sampling.set_main(true);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            TrayAction::Power(mode) => {
                let mut st = self.main_state.lock().unwrap();
                st.power_mode = mode;
                st.power_edit_at = Some(Instant::now());
                let label = match mode { 1 => "省电", 0 => "安静", 3 => "均衡", 2 => "性能", _ => "均衡" };
                st.log(format!("性能释放模式：{}（托盘）", label));
                let plan = match mode { 1 => 0, 2 => 2, _ => 1 };
                if let Some(w) = &self.worker {
                    let _ = w.enqueue(WriteCommand { kind: WriteKind::Power, mode, frame: Vec::new(), label: "tray-power".into() });
                    let _ = w.enqueue(WriteCommand { kind: WriteKind::PowerPlan, mode: plan, frame: Vec::new(), label: label.into() });
                }
            }
            TrayAction::FanCycle => {
                let mut st = self.main_state.lock().unwrap();
                let to_max = st.fan_mode != 1;
                st.fan_mode = if to_max { 1 } else { 0 };
                st.fan_edit_at = Some(Instant::now());
                st.log(if to_max { "风扇：最大（快捷键/托盘）" } else { "风扇：自动（快捷键/托盘）" });
                let _ = self.worker.as_ref().map(|w| w.enqueue(WriteCommand {
                    kind: WriteKind::Fan, mode: if to_max { 1 } else { 0 },
                    frame: Vec::new(), label: "fan-cycle".into(),
                }));
            }
            TrayAction::Gpu(mode) => {
                let mut st = self.main_state.lock().unwrap();
                st.gpu_staged = Some(mode);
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
                self.sampling.set_main(false);
                self.sampling.set_mini(false);
                *self.stop.lock().unwrap() = true;
                self.sampling.wake();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                std::process::exit(0);
            }
        }
    }
}

impl eframe::App for RuntimeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !ctx.input(|i| i.events.is_empty()) {
            self.last_activity_at = Some(Instant::now());
        }
        let power_save = self.main_state.lock().unwrap().sys_toggles[3]
            && self.last_activity_at.map(|t| t.elapsed() >= std::time::Duration::from_secs(30)).unwrap_or(false);
        let repaint_ms = if power_save { 1000 } else { 400 };
        if self.start_hidden {
            self.start_hidden = false;
            self.main_visible = false;
            self.sampling.set_main(false);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        let mut actions = Vec::new();
        if let Some(tray) = &mut self.tray {
            actions.extend(tray.poll());
            let st = self.main_state.lock().unwrap();
            let (pm, fm) = (st.power_mode, st.fan_mode);
            drop(st);
            let mv = *self.mini_open.lock().unwrap();
            let sig = (pm, mv, fm == 1);
            if self.last_tray_sync != Some(sig) {
                self.last_tray_sync = Some(sig);
                tray.sync(pm, mv, fm == 1);
            }
        }
        if let Some(rx) = &self.hotkey_rx {
            while let Ok(a) = rx.try_recv() { actions.push(a); }
        }
        for a in actions { self.handle_action(a, ctx); }
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let main_now_visible = self.main_visible && !minimized;
        self.sampling.set_main(main_now_visible);

        let snap = self.shared.lock().unwrap().clone();
        let tray_overview = self.main_state.lock().unwrap().sys_toggles[5];
        if let Some(tray) = &mut self.tray {
            tray.sync_tooltip(tray_overview, &snap);
        }
        let gap = self.last_tick.elapsed();
        self.last_tick = Instant::now();
        // S3 睡眠 / 休眠恢复看门狗（v1.1：停摆 ≥45s → 灯控芯片失忆，重新注入）
        if gap >= std::time::Duration::from_secs(45) {
            self.led_injected = false;
            // S3 唤醒后等 10 秒让 EC/USB 稳定，避开唤醒瞬间的 HID 写入
            self.resume_inject_at = Some(Instant::now() + std::time::Duration::from_secs(10));
            if self.last_led_inject_at.map(|t| t.elapsed() >= std::time::Duration::from_secs(5)).unwrap_or(true) {
                self.main_state.lock().unwrap().log(format!("RESUME: 系统停摆 {} 秒，10 秒后重注入键盘灯", gap.as_secs()));
            }
        }
        if self.resume_inject_at.map(|t| Instant::now() >= t).unwrap_or(false) {
            self.resume_inject_at = None;
        }
        let resume_ready = self.resume_inject_at.is_none();
        if !self.led_injected && resume_ready && self.worker.is_some() && !snap.led_mirror.is_empty() {
            let src = if self.settings.led.is_some() {
                self.resolve_led_config(&snap.led_mirror);
                "settings.json"
            } else if self.resolve_led_config(&snap.led_mirror) {
                "EC 镜像"
            } else {
                ""
            };
            if !src.is_empty() {
                self.inject_led(src);
            }
            self.led_injected = true;
        }
        let auto_rules = self.main_state.lock().unwrap().sys_toggles[8];
        let fired = if let Some(w) = &mut self.watcher {
            w.tick(auto_rules, &snap, &self.settings.watchers)
        } else { Vec::new() };
        {
            let mut st = self.main_state.lock().unwrap();
            for msg in fired { st.log(msg); }
            st.sync_from_snapshot(&snap);
            let prev_ac = self.last_on_ac;
            self.last_on_ac = Some(snap.on_ac);
            if st.auto_switch && prev_ac.map(|p| p != snap.on_ac).unwrap_or(false) {
                let mode = if snap.on_ac { 2 } else { 1 };
                st.power_mode = mode;
                st.power_edit_at = Some(Instant::now());
                st.log(if snap.on_ac { "插电自动切换 → 性能" } else { "拔电自动切换 → 省电" });
                let _ = self.worker.as_ref().map(|w| w.enqueue(WriteCommand {
                    kind: WriteKind::Power, mode, frame: Vec::new(), label: "auto-ac-switch".into(),
                }));
            }
            // 曲线写入并读回一致后解除编辑锁（记录最近一次成功确认时刻，不被后续其它写覆盖）
            let last_write = self.worker.as_ref().and_then(|w| w.last_write.lock().unwrap().clone());
            if let Some(r) = last_write.as_ref().filter(|r| r.kind == WriteKind::Curve) {
                st.confirm_curve_write(r.at, r.ok);
            }
            let curve_confirmed = st.curve_confirmed_at.zip(st.curve_last_edit_at)
                .map(|(c, e)| c >= e).unwrap_or(false);
            if last_write.as_ref().map(|r| r.kind == WriteKind::Boost && !r.ok).unwrap_or(false) {
                st.curve_dirty = false; // 强冷超时已还原风扇，解除编辑锁
            }
            if st.curve_dirty && curve_confirmed && snap.runtime_t.len() >= 4 && snap.runtime_raw.len() >= 4 {
                let t2 = snap.runtime_t[1] as i32;
                let t3 = snap.runtime_t[2] as i32;
                let d2 = (snap.runtime_raw[1] as f64 / 255.0 * 100.0).round() as i32;
                let d3 = (snap.runtime_raw[2] as f64 / 255.0 * 100.0).round() as i32;
                if t2 == st.t2 && t3 == st.t3 && (d2 - st.d2).abs() <= 3 && (d3 - st.d3).abs() <= 3 {
                    st.curve_dirty = false;
                }
            }
            if st.scene >= 0 && st.power_mode != [2, 0, 1][st.scene.clamp(0, 2) as usize] {
                st.scene = -1; // 电源模式被别处改动时，清除过期的场景高亮
            }
            st.runtime_sec = self.started_at.elapsed().as_secs();
            // 2 秒白亮测试闪烁结束后自动还原原灯效（发真实 HID 帧 + 镜像）
            let mut restore_led = None;
            if let Some(until) = st.test_blink_until {
                if Instant::now() >= until {
                    st.test_blink_until = None;
                    restore_led = Some((st.led_reports(st.led_rgb), st.led_mirror_frame(&[])));
                    let rgb = st.led_rgb;
                    st.log(format!("测试闪烁结束，已还原原色 #{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));
                }
            }
            if let Some((reports, mirror)) = restore_led {
                if let Some(w) = &self.worker {
                    let _ = w.enqueue(WriteCommand { kind: WriteKind::Led, mode: 0, frame: reports, label: "led-restore".into() });
                    let _ = w.enqueue(WriteCommand { kind: WriteKind::LedMirror, mode: 0, frame: mirror, label: "led-mirror".into() });
                }
            }
            if let Some(last) = last_write.as_ref() {
                if self.last_write_at.map(|t| last.at > t).unwrap_or(true) {
                    self.last_write_at = Some(last.at);
                    st.last_write_ok = Some(last.ok);
                    if last.kind == WriteKind::Curve && !last.ok {
                        st.curve_dirty = false; // 曲线写入失败，EC 已回退 Auto，解除编辑锁
                    }
                    if last.kind == WriteKind::Boost && !last.ok {
                        st.sys_toggles[7] = false; // 强冷超时已自动还原，同步开关状态
                    }
                    if !last.ok && matches!(last.kind, WriteKind::Power | WriteKind::Fan | WriteKind::FlexiCharger | WriteKind::Brightness) {
                        st.power_edit_at = None;
                        st.fan_edit_at = None;
                        st.trip_edit_at = None; // 写入失败，立即回填真实硬件状态
                        st.bright_edit_at = None;
                    }
                    if !last.ok && matches!(last.kind, WriteKind::Touchpad | WriteKind::NumLock | WriteKind::Keyboard) {
                        st.dev_edit_at = None; // 设备写入失败，立即回填实时读回状态
                    }
                    st.log(if last.ok { last.message.clone() } else { format!("写入失败：{}", last.message) });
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
                | (((ms.layout == crate::ui::mini::MiniLayout::Column) as u64) << 24)
                | ((st.auto_switch as u64) << 25);
            let led_sig = st.led_mode as u64
                | ((st.led_swatch as i64 + 4) as u64) << 8
                | ((st.led_rgb[0] as u64) << 16) | ((st.led_rgb[1] as u64) << 24) | ((st.led_rgb[2] as u64) << 32)
                | ((st.led_bright as u64) << 40) | ((st.led_speed as u64) << 44);
            let led_sig = led_sig | ((st.led_dir as u64) << 48);
            let led_changed = led_sig != self.led_sig;
            if led_changed { self.led_sig = led_sig; }
            let cur_pos = *self.mini_pos.lock().unwrap();
            let pos_changed = cur_pos.map(|p| {
                self.settings.mini_pos_x.map(|x| (x - p[0]).abs() > 1.0).unwrap_or(true)
                    || self.settings.mini_pos_y.map(|y| (y - p[1]).abs() > 1.0).unwrap_or(true)
            }).unwrap_or(false);
            let sig_changed = sig != self.last_settings_sig;
            if sig_changed || led_changed || pos_changed {
                // 仅小窗位置变化时限频 1s 落盘，避免拖动过程中高频写 settings.json
                let pos_only_throttled = !sig_changed && !led_changed
                    && self.last_settings_save_at.map(|t| t.elapsed() < std::time::Duration::from_secs(1)).unwrap_or(false);
                if !pos_only_throttled {
                    self.last_settings_sig = sig;
                    if led_changed { self.settings.led = Some(st.led_config()); }
                    if let Some(p) = cur_pos { self.settings.mini_pos_x = Some(p[0]); self.settings.mini_pos_y = Some(p[1]); }
                    self.settings.theme = if st.dark { "dark" } else { "light" }.into();
                    self.settings.mini_opacity = ms.opacity_pct;
                    self.settings.mini_topmost = ms.topmost as i32;
                    self.settings.mini_fullscreen_only = ms.fullscreen_only as i32;
                    self.settings.mini_layout = if ms.layout == crate::ui::mini::MiniLayout::Column { "column" } else { "row" }.into();
                    self.settings.watcher_engine = st.sys_toggles[8] as i32;
                    if st.sys_toggles[8] && self.settings.watchers.as_array().map(|a| a.is_empty()).unwrap_or(true) {
                        self.settings.watchers = serde_json::json!([
                            { "when": "cpu_temp>", "value": 92, "action": "boost" }
                        ]);
                    }
                    self.settings.auto_switch = st.auto_switch;
            self.settings.start_to_tray = st.sys_toggles[1];
            self.settings.auto_start_show_window = st.sys_toggles[4];
                    self.settings.idle_auto = st.sys_toggles[3] as i32;
                    self.settings.mini_drawer = st.sys_toggles[5] as i32;
                    self.settings.mini_window = if *self.mini_open.lock().unwrap() { 1 } else { 0 };
                    self.settings.hotkeys = serde_json::json!({ "Enabled": if st.sys_toggles[6] { 1 } else { 0 } });
                    let path = crate::core::settings::settings_path();
                    let _ = self.settings.save(&path);
                    self.last_settings_save_at = Some(Instant::now());
                }
            }
        }
        let pal = if dark { Palette::dark() } else { Palette::light() };
        // 主题不变时不再每帧重建 Visuals / Style；只在真正切换深浅色时应用。
        if self.last_dark != Some(dark) {
            self.last_dark = Some(dark);
            pal.apply(ctx);
        }

        if main_now_visible {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(pal.bg))
                .show(ctx, |ui| {
                    let mut audit = Audit::runtime("runtime-main", MAIN_SIZE, ctx.pixels_per_point());
                    let mut canvas = Canvas::new(ui, &pal, &mut audit);
                    paint_main(&mut canvas, &mut self.main_state.lock().unwrap(), &snap, self.worker.as_ref());
                });
        }

        // 系统页「全局热键」开关：动态安装/卸载 WH_KEYBOARD_LL，状态如实反馈
        let want_hotkeys = self.main_state.lock().unwrap().sys_toggles[6];
        if want_hotkeys != self._hotkeys.is_some() {
            if want_hotkeys {
                if let Ok((hk, rx)) = GlobalHotkeys::install() {
                    self._hotkeys = Some(hk);
                    self.hotkey_rx = Some(rx);
                    self.main_state.lock().unwrap().log("全局热键已开启：Ctrl+Alt+1~4 切电源、5 切风扇（无 OSD）");
                } else {
                    let mut st = self.main_state.lock().unwrap();
                    st.sys_toggles[6] = false;
                    st.last_write_ok = Some(false);
                    st.log("全局热键安装失败，已关闭");
                }
            } else {
                self._hotkeys = None;
                self.hotkey_rx = None;
                self.main_state.lock().unwrap().log("全局热键已卸载");
            }
        }

        if let Some(v) = self.main_state.lock().unwrap().mini_open_request.take() {
            *self.mini_open.lock().unwrap() = v;
            if !v { self.sampling.set_mini(false); }
        }

        if *self.mini_open.lock().unwrap() {
            let shared = self.shared.clone();
            let mini_state = self.mini_state.clone();
            let mini_pos = self.mini_pos.clone();
            let mini_open = self.mini_open.clone();
            let main_state = self.main_state.clone();
            let last_style = self.mini_last_style.clone();
            let last_vis = self.mini_last_vis.clone();
            let last_layout = self.mini_last_layout.clone();
            let cached_builder = self.mini_builder.clone();
            let repaint_ms = if power_save { 1000 } else { 400 };
            let layout = self.mini_state.lock().unwrap().layout;
            let pal_c = pal.clone();
            let sampling = self.sampling.clone();
            let dark_c = dark;
            let worker_mini = self.worker.clone();
            let (ico_rgba, ico_w, ico_h) = crate::ui::assets::app_icon_rgba_sized(64);
            let builder = cached_builder.lock().unwrap().clone();
            let builder = builder.unwrap_or_else(|| {
                let mut b = egui::ViewportBuilder::default()
                    .with_icon(egui::IconData { rgba: ico_rgba, width: ico_w, height: ico_h })
                    .with_title(crate::ui::app::MINI_TITLE)
                    .with_inner_size(layout.size())
                    .with_resizable(false)
                    .with_decorations(false)
                    .with_transparent(true);
                if let Some(pos) = *mini_pos.lock().unwrap() { b = b.with_position(pos); }
                if self.mini_state.lock().unwrap().topmost { b = b.with_always_on_top(); }
                *cached_builder.lock().unwrap() = Some(b.clone());
                b
            });
            ctx.show_viewport_deferred(ViewportId::from_hash_of("clevo-mini"), builder,
                move |vctx, _class| {
                    // 先判定小窗是否应该显示；隐藏时不做快照克隆、布局或绘制。
                    let mut want_vis;
                    let mut exit_clicked = false;
                    let mut power_clicked = None;
                    {
                        let mut st = mini_state.lock().unwrap();
                        want_vis = if st.fullscreen_only { foreground_is_fullscreen() } else { true };
                        if want_vis {
                            if let Some(r) = vctx.input(|i| i.viewport().inner_rect) {
                                *mini_pos.lock().unwrap() = Some([r.min.x, r.min.y]);
                            }
                            let snap = shared.lock().unwrap().clone();
                            let mut audit = Audit::runtime("runtime-mini", st.layout.size(), vctx.pixels_per_point());
                            let out = paint_mini(vctx, &mut st, &snap, &pal_c, &mut audit);
                            if out.drag_requested {
                                vctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            }
                            if out.exit_clicked {
                                exit_clicked = true;
                                want_vis = false;
                            }
                            power_clicked = out.power_clicked;
                        }
                    }
                    if exit_clicked {
                        *mini_open.lock().unwrap() = false;
                        *cached_builder.lock().unwrap() = None;
                        main_state.lock().unwrap().sys_toggles[2] = false;
                        *last_style.lock().unwrap() = None;
                    }
                    if let Some(mode) = power_clicked {
                        let label = match mode { 1 => "省电", 0 => "安静", 3 => "均衡", 2 => "性能", _ => "均衡" };
                        let plan = match mode { 1 => 0, 2 => 2, _ => 1 };
                        {
                            let mut ms = main_state.lock().unwrap();
                            ms.power_mode = mode;
                            ms.power_edit_at = Some(Instant::now());
                            ms.log(format!("性能释放模式：{}（小窗）", label));
                        }
                        if let Some(w) = &worker_mini {
                            let _ = w.enqueue(WriteCommand { kind: WriteKind::Power, mode, frame: Vec::new(), label: "mini-power".into() });
                            let _ = w.enqueue(WriteCommand { kind: WriteKind::PowerPlan, mode: plan, frame: Vec::new(), label: label.into() });
                        }
                    }
                    sampling.set_mini(want_vis);
                    if want_vis != *last_vis.lock().unwrap() {
                        *last_vis.lock().unwrap() = want_vis;
                        vctx.send_viewport_cmd(egui::ViewportCommand::Visible(want_vis));
                    }
                    if want_vis {
                        // 横排 520×176 / 竖排 300×320：布局切换时必须同步调整原生窗口尺寸，
                        // 否则窗口仍保持旧尺寸，竖排内容会被裁掉下半部分。
                        let layout_now = mini_state.lock().unwrap().layout;
                        let prev_layout = *last_layout.lock().unwrap();
                        if prev_layout != Some(layout_now) {
                            *last_layout.lock().unwrap() = Some(layout_now);
                            if let Some(old_layout) = prev_layout {
                                let screen = crate::core::os::primary_screen_size();
                                let new_size = layout_now.size();
                                let old_size = old_layout.size();
                                let cur = mini_pos.lock().unwrap().unwrap_or_else(|| {
                                    crate::ui::mini::default_mini_pos(new_size, screen)
                                });
                                let new_pos = crate::ui::mini::reposition_after_layout(cur, old_size, new_size, screen);
                                *mini_pos.lock().unwrap() = Some(new_pos);
                                if let Some(b) = cached_builder.lock().unwrap().as_mut() {
                                    b.inner_size = Some(new_size.into());
                                    b.position = Some(new_pos.into());
                                }
                                vctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(new_pos.into()));
                                vctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(new_size.into()));
                            }
                        }
                        let (op, top) = {
                            let st = mini_state.lock().unwrap();
                            (st.opacity_pct, st.topmost)
                        };
                        let prev = *last_style.lock().unwrap();
                        if prev != Some((op, top, dark_c)) {
                            if prev.map(|(_, _, d)| d != dark_c).unwrap_or(true) {
                                pal_c.apply(vctx);
                            }
                            *last_style.lock().unwrap() = Some((op, top, dark_c));
                            if prev.map(|(o, t, _)| o != op || t != top).unwrap_or(true) {
                                apply_window_style(crate::ui::app::MINI_TITLE, op, top);
                            }
                        }
                    }
                    vctx.request_repaint_after(std::time::Duration::from_millis(repaint_ms));
                });
        }
        // 关闭按钮：收进托盘开关开启时隐藏主窗，否则立即停采样、还原强冷风扇、退出
        let mut st = self.main_state.lock().unwrap();
        if st.exit_requested {
            st.exit_requested = false;
            if st.sys_toggles[1] {
                self.main_visible = false;
                self.sampling.set_main(false);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                st.log("主面板已收进托盘，右键托盘可唤出或退出");
            } else {
                if let Some(p) = *self.mini_pos.lock().unwrap() {
                    self.settings.mini_pos_x = Some(p[0]);
                    self.settings.mini_pos_y = Some(p[1]);
                }
                let path = crate::core::settings::settings_path();
                let _ = self.settings.save(&path);
                *self.stop.lock().unwrap() = true;
                self.sampling.set_main(false);
                self.sampling.set_mini(false);
                self.sampling.wake();
                drop(self.worker.take());
                std::process::exit(0);
            }
        }
        // 只在主窗可见时给根视口预约重绘。主窗隐藏后 Windows 不会给隐藏 HWND 投递
        // WM_PAINT，eframe/winit 的 request_redraw 会落空并停在 ControlFlow::Poll 忙等；
        // 小窗有独立视口自行驱动，主循环改为由托盘事件线程按需唤醒（wake_main_window）。
        if self.main_visible && !minimized {
            ctx.request_repaint_after(std::time::Duration::from_millis(repaint_ms));
        }
    }
}

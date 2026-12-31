//! 系统托盘：左键单击/双击默认开监控小窗，右键保留电源/显卡/主面板/修复驱动/退出。
//! 菜单项带勾选态，随主窗口实时同步。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    ShowMini,
    ShowMain,
    Power(i32),
    FanCycle,
    Gpu(i32),
    RepairDriver,
    Exit,
}

pub struct TrayHost {
    _icon: TrayIcon,
    mini_item: CheckMenuItem,
    power_items: [(i32, CheckMenuItem); 4],
    fan_max_item: CheckMenuItem,
    last_tooltip: String,
    action_rx: crossbeam_channel::Receiver<TrayAction>,
    pump_stop: Arc<AtomicBool>,
    pump: Option<JoinHandle<()>>,
}

fn make_icon() -> Icon {
    let (rgba, w, h) = crate::ui::assets::app_icon_rgba_sized(32);
    Icon::from_rgba(rgba, w, h).unwrap_or_else(|_| {
        let mut rgba = Vec::with_capacity(32 * 32 * 4);
        for y in 0..32u32 {
            for x in 0..32u32 {
                let d = ((x as f32 - 15.5).powi(2) + (y as f32 - 15.5).powi(2)).sqrt();
                let (r, g, b, a) = if d <= 14.0 { (56, 189, 248, 255) } else { (0, 0, 0, 0) };
                rgba.extend_from_slice(&[r, g, b, a]);
            }
        }
        Icon::from_rgba(rgba, 32, 32).expect("托盘图标构造失败")
    })
}

impl TrayHost {
    pub fn build() -> Result<Self, String> {
        let menu = Menu::new();
        // 必须使用显式 ID：muda 的 new() 会生成内部数字 ID，不能拿中文标题当 MenuId 匹配。
        let mini_item = CheckMenuItem::with_id("show-mini", "性能监控小窗", true, false, None);
        let main = MenuItem::with_id("show-main", "显示主面板", true, None);
        let power = Submenu::new("电源模式", true);
        let power_items = [
            (1, CheckMenuItem::with_id("power-1", "省电", true, false, None)),
            (0, CheckMenuItem::with_id("power-0", "安静", true, false, None)),
            (3, CheckMenuItem::with_id("power-3", "均衡", true, false, None)),
            (2, CheckMenuItem::with_id("power-2", "性能", true, false, None)),
        ];
        for (_, item) in &power_items { power.append(item).map_err(|e| e.to_string())?; }
        let fan_max_item = CheckMenuItem::with_id("fan-max", "风扇最大（Ctrl+Alt+5）", true, false, None);
        let gpu = Submenu::new("显卡模式（需重启生效）", true);
        let g0 = MenuItem::with_id("gpu-0", "核显", true, None);
        let g1 = MenuItem::with_id("gpu-1", "独显", true, None);
        let g2 = MenuItem::with_id("gpu-2", "动态", true, None);
        gpu.append_items(&[&g0, &g1, &g2]).map_err(|e| e.to_string())?;
        let repair = MenuItem::with_id("repair-dchu", "修复 DCHU 驱动", true, None);
        let exit = MenuItem::with_id("exit", "退出", true, None);
        menu.append_items(&[
            &mini_item, &main, &PredefinedMenuItem::separator(),
            &power, &fan_max_item, &gpu, &PredefinedMenuItem::separator(), &repair, &exit,
        ]).map_err(|e| e.to_string())?;
        let icon = TrayIconBuilder::new()
            .with_icon(make_icon())
            .with_tooltip("ClevoHelper · X370SN")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| e.to_string())?;
        // 托盘事件不能只在 eframe 的 update() 里轮询：主面板收进托盘后窗口不可见，
        // Windows 不会给隐藏窗口投递重绘，update() 随之停摆，菜单动作就永远没人消费。
        // 这里用独立线程阻塞等待 tray/menu 事件，入队后主动唤醒主窗口跑一帧 update()。
        let (action_tx, action_rx) = crossbeam_channel::unbounded::<TrayAction>();
        let pump_stop = Arc::new(AtomicBool::new(false));
        let stop = pump_stop.clone();
        let pump = std::thread::Builder::new()
            .name("clevo-tray-pump".into())
            .spawn(move || tray_pump(action_tx, stop))
            .map_err(|e| format!("tray pump: {e}"))?;
        Ok(Self { _icon: icon, mini_item, power_items, fan_max_item,
            last_tooltip: "ClevoHelper · X370SN".into(), action_rx, pump_stop, pump: Some(pump) })
    }

    /// 托盘速览：按遥测动态更新悬停提示（仅在文本变化时调用 Win32）
    pub fn sync_tooltip(&mut self, enabled: bool, snap: &crate::core::telemetry::TelemetrySnapshot) {
        let text = if enabled {
            let cpu = snap.cpu_temp.map(|v| format!("{}°", v.round())).unwrap_or_else(|| "--°".into());
            let gpu = snap.gpu_temp.map(|v| format!("{}°", v.round())).unwrap_or_else(|| "--°".into());
            let batt = snap.battery_percent.map(|v| format!("{}%", v.round())).unwrap_or_else(|| "--%".into());
            format!("ClevoHelper · CPU {} · GPU {} · 电量 {}", cpu, gpu, batt)
        } else { "ClevoHelper · X370SN".into() };
        if text != self.last_tooltip {
            self.last_tooltip = text.clone();
            let _ = self._icon.set_tooltip(Some(text));
        }
    }

    /// 同步勾选态：电源模式、小窗显示与风扇最大状态
    pub fn sync(&self, power_mode: i32, mini_visible: bool, fan_max: bool) {
        self.mini_item.set_checked(mini_visible);
        self.fan_max_item.set_checked(fan_max);
        for (mode, item) in &self.power_items { item.set_checked(*mode == power_mode); }
    }

    /// 取走托盘后台线程已解析好的动作；不再直接碰 tray-icon/muda 的全局接收器。
    pub fn poll(&self) -> Vec<TrayAction> {
        self.action_rx.try_iter().collect()
    }
}

impl Drop for TrayHost {
    fn drop(&mut self) {
        self.pump_stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.pump.take() {
            let _ = h.join();
        }
    }
}

fn tray_pump(tx: crossbeam_channel::Sender<TrayAction>, stop: Arc<AtomicBool>) {
    use crossbeam_channel::select;
    let tray_rx = TrayIconEvent::receiver();
    let menu_rx = tray_icon::menu::MenuEvent::receiver();
    while !stop.load(Ordering::Relaxed) {
        let mut fired = false;
        select! {
            recv(tray_rx) -> msg => {
                if let Ok(ev) = msg {
                    if let Some(action) = action_from_tray_event(ev) {
                        let _ = tx.send(action);
                        fired = true;
                    }
                }
            },
            recv(menu_rx) -> msg => {
                if let Ok(ev) = msg {
                    if let Some(action) = action_from_menu_id(&ev.id.0) {
                        let _ = tx.send(action);
                        fired = true;
                    }
                }
            },
            default(std::time::Duration::from_millis(200)) => {}
        }
        if fired {
            crate::platform::win32::wake_main_window();
        }
    }
}

fn action_from_tray_event(ev: TrayIconEvent) -> Option<TrayAction> {
    match ev {
        // 左键单击与双击都唤出小窗（重复触发由 handle_action 幂等处理）
        TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
        | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => Some(TrayAction::ShowMini),
        _ => None,
    }
}

fn action_from_menu_id(id: &str) -> Option<TrayAction> {
    Some(match id {
        "show-mini" => TrayAction::ShowMini,
        "show-main" => TrayAction::ShowMain,
        "power-1" => TrayAction::Power(1),
        "power-0" => TrayAction::Power(0),
        "power-3" => TrayAction::Power(3),
        "power-2" => TrayAction::Power(2),
        "fan-max" => TrayAction::FanCycle,
        "gpu-0" => TrayAction::Gpu(0),
        "gpu-1" => TrayAction::Gpu(1),
        "gpu-2" => TrayAction::Gpu(2),
        "repair-dchu" => TrayAction::RepairDriver,
        "exit" => TrayAction::Exit,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{action_from_menu_id, action_from_tray_event, TrayAction};
    use tray_icon::dpi::PhysicalPosition;
    use tray_icon::{MouseButton, MouseButtonState, Rect, TrayIconEvent, TrayIconId};

    fn click(button: MouseButton, button_state: MouseButtonState) -> TrayIconEvent {
        TrayIconEvent::Click {
            id: TrayIconId::new("test"),
            position: PhysicalPosition::new(0.0, 0.0),
            rect: Rect::default(),
            button,
            button_state,
        }
    }

    #[test]
    fn menu_ids_map_to_expected_actions() {
        assert_eq!(action_from_menu_id("show-mini"), Some(TrayAction::ShowMini));
        assert_eq!(action_from_menu_id("show-main"), Some(TrayAction::ShowMain));
        assert_eq!(action_from_menu_id("fan-max"), Some(TrayAction::FanCycle));
        assert_eq!(action_from_menu_id("gpu-1"), Some(TrayAction::Gpu(1)));
        assert_eq!(action_from_menu_id("power-3"), Some(TrayAction::Power(3)));
        assert_eq!(action_from_menu_id("exit"), Some(TrayAction::Exit));
        // 旧实现误把中文标题当 MenuId；muda 实际给的是自动数字 ID，这里明确防止回归
        assert_eq!(action_from_menu_id("性能监控小窗"), None);
        assert_eq!(action_from_menu_id("1"), None);
        assert_eq!(action_from_menu_id("未知菜单"), None);
    }

    #[test]
    fn tray_left_clicks_open_mini_and_other_buttons_are_ignored() {
        assert_eq!(action_from_tray_event(click(MouseButton::Left, MouseButtonState::Up)), Some(TrayAction::ShowMini));
        assert_eq!(action_from_tray_event(click(MouseButton::Right, MouseButtonState::Up)), None);
        assert_eq!(action_from_tray_event(click(MouseButton::Left, MouseButtonState::Down)), None);
        assert_eq!(action_from_tray_event(TrayIconEvent::DoubleClick {
            id: TrayIconId::new("test"),
            position: PhysicalPosition::new(0.0, 0.0),
            rect: Rect::default(),
            button: MouseButton::Left,
        }), Some(TrayAction::ShowMini));
    }
}

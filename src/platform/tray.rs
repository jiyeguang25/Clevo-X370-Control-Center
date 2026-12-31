//! 系统托盘：左键单击/双击默认开监控小窗，右键保留电源/显卡/主面板/修复驱动/退出。
//! 菜单项带勾选态，随主窗口实时同步。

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
        Ok(Self { _icon: icon, mini_item, power_items, fan_max_item,
            last_tooltip: "ClevoHelper · X370SN".into() })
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

    /// 轮询托盘与菜单事件（必须在创建 TrayHost 的线程调用）
    pub fn poll(&self) -> Vec<TrayAction> {
        let mut out = Vec::new();
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            match ev {
                // 左键单击与双击都唤出小窗（重复触发由 handle_action 幂等处理）
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
                | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => out.push(TrayAction::ShowMini),
                _ => {}
            }
        }
        while let Ok(ev) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            if let Some(action) = action_from_menu_id(&ev.id.0) { out.push(action); }
        }
        out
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
    use super::{action_from_menu_id, TrayAction};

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
}

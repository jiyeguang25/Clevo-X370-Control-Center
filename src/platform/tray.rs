//! 系统托盘：双击默认开监控小窗，右键保留电源/显卡/主面板/修复驱动/退出。
//! 菜单项带勾选态，随主窗口实时同步。

use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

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
    let (rgba, w, h) = crate::ui::assets::app_icon_rgba();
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
        let mini_item = CheckMenuItem::new("性能监控小窗", true, false, None);
        let main = MenuItem::new("显示主面板", true, None);
        let power = Submenu::new("电源模式", true);
        let power_items = [
            (1, CheckMenuItem::new("省电", true, false, None)),
            (0, CheckMenuItem::new("安静", true, false, None)),
            (3, CheckMenuItem::new("均衡", true, false, None)),
            (2, CheckMenuItem::new("性能", true, false, None)),
        ];
        for (_, item) in &power_items { power.append(item).map_err(|e| e.to_string())?; }
        let fan_max_item = CheckMenuItem::new("风扇最大（Ctrl+Alt+5）", true, false, None);
        let gpu = Submenu::new("显卡模式（需重启生效）", true);
        let g0 = MenuItem::new("核显", true, None);
        let g1 = MenuItem::new("独显", true, None);
        let g2 = MenuItem::new("动态", true, None);
        gpu.append_items(&[&g0, &g1, &g2]).map_err(|e| e.to_string())?;
        let repair = MenuItem::new("修复 DCHU 驱动", true, None);
        let exit = MenuItem::new("退出", true, None);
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
            if matches!(ev, TrayIconEvent::DoubleClick { .. }) {
                out.push(TrayAction::ShowMini);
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
        "性能监控小窗" => TrayAction::ShowMini,
        "显示主面板" => TrayAction::ShowMain,
        "省电" => TrayAction::Power(1),
        "安静" => TrayAction::Power(0),
        "均衡" => TrayAction::Power(3),
        "性能" => TrayAction::Power(2),
        "风扇最大（Ctrl+Alt+5）" => TrayAction::FanCycle,
        "核显" => TrayAction::Gpu(0),
        "独显" => TrayAction::Gpu(1),
        "动态" => TrayAction::Gpu(2),
        "修复 DCHU 驱动" => TrayAction::RepairDriver,
        "退出" => TrayAction::Exit,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{action_from_menu_id, TrayAction};

    #[test]
    fn menu_ids_map_to_expected_actions() {
        assert_eq!(action_from_menu_id("性能监控小窗"), Some(TrayAction::ShowMini));
        assert_eq!(action_from_menu_id("风扇最大（Ctrl+Alt+5）"), Some(TrayAction::FanCycle));
        assert_eq!(action_from_menu_id("独显"), Some(TrayAction::Gpu(1)));
        assert_eq!(action_from_menu_id("退出"), Some(TrayAction::Exit));
        assert_eq!(action_from_menu_id("未知菜单"), None);
    }
}

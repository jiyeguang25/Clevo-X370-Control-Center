//! 系统托盘：双击默认开监控小窗，右键保留电源/显卡/主面板/修复驱动/退出。

use tray_icon::menu::{Menu, MenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    ShowMini,
    ShowMain,
    Power(i32),
    Gpu(i32),
    RepairDriver,
    Exit,
}

pub struct TrayHost {
    _icon: TrayIcon,
}

fn make_icon() -> Icon {
    let w = 32u32;
    let mut rgba = Vec::with_capacity((w * w * 4) as usize);
    for y in 0..w {
        for x in 0..w {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let d = (dx * dx + dy * dy).sqrt();
            let (r, g, b, a) = if d <= 14.0 {
                if d <= 4.0 { (177, 139, 255, 255) }
                else if d <= 8.0 { (14, 24, 40, 255) }
                else { (56, 189, 248, 255) }
            } else { (0, 0, 0, 0) };
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    Icon::from_rgba(rgba, w, w).expect("托盘图标构造失败")
}

impl TrayHost {
    pub fn build() -> Result<Self, String> {
        let menu = Menu::new();
        let mini = MenuItem::new("性能监控小窗", true, None);
        let main = MenuItem::new("显示主面板", true, None);
        let power = Submenu::new("电源模式", true);
        let p1 = MenuItem::new("省电", true, None);
        let p0 = MenuItem::new("安静", true, None);
        let p3 = MenuItem::new("均衡", true, None);
        let p2 = MenuItem::new("性能", true, None);
        power.append_items(&[&p1, &p0, &p3, &p2]).map_err(|e| e.to_string())?;
        let gpu = Submenu::new("显卡模式（需重启生效）", true);
        let g0 = MenuItem::new("核显", true, None);
        let g1 = MenuItem::new("独显", true, None);
        let g2 = MenuItem::new("动态", true, None);
        gpu.append_items(&[&g0, &g1, &g2]).map_err(|e| e.to_string())?;
        let repair = MenuItem::new("修复 DCHU 驱动", true, None);
        let exit = MenuItem::new("退出", true, None);
        menu.append_items(&[&mini, &main, &tray_icon::menu::PredefinedMenuItem::separator(),
            &power, &gpu, &tray_icon::menu::PredefinedMenuItem::separator(), &repair, &exit])
            .map_err(|e| e.to_string())?;
        let icon = TrayIconBuilder::new()
            .with_icon(make_icon())
            .with_tooltip("ClevoHelper · X370SN")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { _icon: icon })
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
            out.push(match ev.id.0.as_str() {
                "性能监控小窗" => TrayAction::ShowMini,
                "显示主面板" => TrayAction::ShowMain,
                "省电" => TrayAction::Power(1),
                "安静" => TrayAction::Power(0),
                "均衡" => TrayAction::Power(3),
                "性能" => TrayAction::Power(2),
                "核显" => TrayAction::Gpu(0),
                "独显" => TrayAction::Gpu(1),
                "动态" => TrayAction::Gpu(2),
                "修复 DCHU 驱动" => TrayAction::RepairDriver,
                "退出" => TrayAction::Exit,
                _ => continue,
            });
        }
        out
    }
}


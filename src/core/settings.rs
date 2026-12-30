//! 强类型 settings.json：serde 自动补默认值，同时兼容 PowerShell v1.5 的 PascalCase 键名
//! 与 Rust v2.0 的 snake_case 键名（双向读取，回滚不丢配置）。

use serde::{Deserialize, Serialize};
use std::path::Path;

fn pascal_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for part in s.split('_') {
        let mut ch = part.chars();
        if let Some(c) = ch.next() {
            for u in c.to_uppercase() { out.push(u); }
            out.push_str(ch.as_str());
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LedConfig {
    #[serde(alias = "Mode")]
    pub mode: String,
    #[serde(alias = "Color")]
    pub color: i32,
    #[serde(alias = "Rainbow")]
    pub rainbow: bool,
    #[serde(alias = "UseCustom")]
    pub use_custom: bool,
    #[serde(alias = "R")]
    pub r: u8,
    #[serde(alias = "G")]
    pub g: u8,
    #[serde(alias = "B")]
    pub b: u8,
    #[serde(alias = "Bright")]
    pub bright: i32,
    #[serde(alias = "Speed")]
    pub speed: i32,
}

impl Default for LedConfig {
    fn default() -> Self {
        Self {
            mode: "wave".into(), color: 0, rainbow: true, use_custom: false,
            r: 255, g: 255, b: 255, bright: 1, speed: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(alias = "StartToTray")]
    pub start_to_tray: bool,
    #[serde(alias = "MiniWindow")]
    pub mini_window: i32,
    #[serde(alias = "MiniLayout")]
    pub mini_layout: String,
    #[serde(alias = "MiniOpacity")]
    pub mini_opacity: i32,
    #[serde(alias = "MiniTopmost")]
    pub mini_topmost: i32,
    #[serde(alias = "MiniFullscreenOnly")]
    pub mini_fullscreen_only: i32,
    #[serde(alias = "MiniPosX")]
    pub mini_pos_x: Option<f32>,
    #[serde(alias = "MiniPosY")]
    pub mini_pos_y: Option<f32>,
    #[serde(alias = "Theme")]
    pub theme: String,
    #[serde(alias = "SceneAuto")]
    pub scene_auto: bool,
    #[serde(alias = "IdleAuto")]
    pub idle_auto: i32,
    #[serde(alias = "MiniDrawer")]
    pub mini_drawer: i32,
    #[serde(alias = "BoostWatchdogSec")]
    pub boost_watchdog_sec: i32,
    #[serde(alias = "WatcherEngine")]
    pub watcher_engine: i32,
    #[serde(alias = "StatusCompact")]
    pub status_compact: i32,
    #[serde(alias = "AutoSwitch")]
    pub auto_switch: bool,
    #[serde(alias = "Led")]
    pub led: Option<LedConfig>,
    #[serde(alias = "FanCurve")]
    pub fan_curve: Option<serde_json::Value>,
    #[serde(alias = "Hotkeys")]
    pub hotkeys: serde_json::Value,
    #[serde(alias = "Watchers")]
    pub watchers: serde_json::Value,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_to_tray: true, mini_window: 0, mini_layout: "row".into(),
            mini_opacity: 100, mini_topmost: 1, mini_fullscreen_only: 0,
            mini_pos_x: None, mini_pos_y: None,
            theme: "dark".into(), scene_auto: false, idle_auto: 0, mini_drawer: 1,
            boost_watchdog_sec: 15, watcher_engine: 0, status_compact: 1, auto_switch: false,
            led: None,
            fan_curve: None,
            hotkeys: serde_json::json!({}),
            watchers: serde_json::json!([{ "when": "cpu_temp>", "value": 92, "action": "boost" }]),
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        if let Ok(txt) = std::fs::read_to_string(path) {
            if let Ok(mut s) = serde_json::from_str::<Self>(&txt) {
                s.sanitize();
                return s;
            }
        }
        Self::default()
    }
    /// 统一保存为 v1.5 PowerShell 原生 PascalCase 格式：
    /// 既不产生大小写重复键（PowerShell ConvertFrom-Json 会报错），
    /// 又能让 Rust v2.0 通过 serde alias 无损读取，回滚/前进双向兼容。
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(p) = path.parent() { let _ = std::fs::create_dir_all(p); }
        let mut v = serde_json::to_value(self).map_err(|e| e.to_string())?;
        if let Some(obj) = v.as_object_mut() {
            let keys: Vec<(String, serde_json::Value)> = obj.iter()
                .map(|(k, val)| (pascal_case(k), val.clone())).collect();
            obj.clear();
            for (k, val) in keys { obj.insert(k, val); }
        }
        std::fs::write(path, serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())
    }
    fn sanitize(&mut self) {
        if self.theme != "dark" && self.theme != "light" { self.theme = "dark".into(); }
        if self.mini_layout != "row" && self.mini_layout != "column" { self.mini_layout = "row".into(); }
        self.mini_opacity = self.mini_opacity.clamp(20, 100);
        self.boost_watchdog_sec = self.boost_watchdog_sec.clamp(3, 600);
        if self.mini_pos_x.map(|v| !v.is_finite()).unwrap_or(false) { self.mini_pos_x = None; }
        if self.mini_pos_y.map(|v| !v.is_finite()).unwrap_or(false) { self.mini_pos_y = None; }
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;
    use std::path::PathBuf;

    fn tmp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("clevohelper-test-{}.json", name))
    }

    #[test]
    fn save_uses_pascal_case_keys() {
        let p = tmp_path("pascal");
        let s = Settings::default();
        s.save(&p).unwrap();
        let txt = std::fs::read_to_string(&p).unwrap();
        assert!(txt.contains("\"Theme\""));
        assert!(txt.contains("\"MiniOpacity\""));
        assert!(!txt.contains("\"theme\""));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn legacy_pascal_json_loads_without_duplicate_keys() {
        let p = tmp_path("legacy");
        std::fs::write(&p, r#"{"Theme":"light","MiniOpacity":75,"BoostWatchdogSec":9999,"MiniPosX":null}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!(s.theme, "light");
        assert_eq!(s.mini_opacity, 75);
        assert_eq!(s.boost_watchdog_sec, 600);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn invalid_values_are_sanitized() {
        let p = tmp_path("sanitize");
        std::fs::write(&p, r#"{"Theme":"neon","MiniLayout":"diagonal","MiniOpacity":-20,"MiniPosX":1e30}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!(s.theme, "dark");
        assert_eq!(s.mini_layout, "row");
        assert_eq!(s.mini_opacity, 20);
        assert_eq!(s.mini_pos_x, Some(1e30));
        let mut s2 = Settings::default();
        s2.mini_pos_x = Some(f32::NAN);
        s2.mini_pos_y = Some(f32::INFINITY);
        s2.sanitize();
        assert_eq!(s2.mini_pos_x, None);
        assert_eq!(s2.mini_pos_y, None);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn default_watchers_contain_one_rule() {
        let s = Settings::default();
        assert_eq!(s.watchers.as_array().map(|a| a.len()), Some(1));
        assert!(!s.auto_switch);
        assert!(s.start_to_tray);
    }
}


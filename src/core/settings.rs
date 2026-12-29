//! 强类型 settings.json：serde 自动补默认值，兼容旧版 PowerShell 配置且自然忽略已删除的 OSD 键。

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub start_to_tray: bool,
    pub mini_window: i32,
    pub mini_layout: String,
    pub mini_opacity: i32,
    pub mini_topmost: i32,
    pub mini_fullscreen_only: i32,
    pub theme: String,
    pub scene_auto: bool,
    pub idle_auto: i32,
    pub mini_drawer: i32,
    pub boost_watchdog_sec: i32,
    pub watcher_engine: i32,
    pub status_compact: i32,
    pub hotkeys: serde_json::Value,
    pub watchers: serde_json::Value,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_to_tray: true, mini_window: 0, mini_layout: "row".into(),
            mini_opacity: 100, mini_topmost: 1, mini_fullscreen_only: 0,
            theme: "dark".into(), scene_auto: false, idle_auto: 0, mini_drawer: 1,
            boost_watchdog_sec: 15, watcher_engine: 0, status_compact: 1,
            hotkeys: serde_json::json!({}), watchers: serde_json::json!([]),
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
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(p) = path.parent() { let _ = std::fs::create_dir_all(p); }
        std::fs::write(path, serde_json::to_string_pretty(self).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())
    }
    fn sanitize(&mut self) {
        if self.theme != "dark" && self.theme != "light" { self.theme = "dark".into(); }
        if self.mini_layout != "row" && self.mini_layout != "column" { self.mini_layout = "row".into(); }
        self.mini_opacity = self.mini_opacity.clamp(20, 100);
        self.boost_watchdog_sec = self.boost_watchdog_sec.clamp(3, 600);
    }
}


//! 强类型 settings.json：serde 自动补默认值，同时兼容 PowerShell v1.5 的 PascalCase 键名
//! 与 Rust v2.0 的 snake_case 键名（双向读取，回滚不丢配置）。

use serde::{Deserialize, Serialize};
use std::path::Path;

/// 检测顶层是否存在仅大小写不同的重复键（PowerShell ConvertFrom-Json 会报错）
pub fn has_case_duplicate_keys(v: &serde_json::Value) -> bool {
    let Some(obj) = v.as_object() else { return false; };
    let mut seen = std::collections::HashSet::new();
    obj.keys().any(|k| !seen.insert(k.to_ascii_lowercase()))
}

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
    #[serde(alias = "Dir")]
    pub dir: i32,
}

impl Default for LedConfig {
    fn default() -> Self {
        Self {
            mode: "wave".into(), color: 0, rainbow: true, use_custom: false,
            r: 255, g: 255, b: 255, bright: 1, speed: 1, dir: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(alias = "StartToTray")]
    pub start_to_tray: bool,
    #[serde(alias = "AutoStartShowWindow")]
    pub auto_start_show_window: bool,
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
            start_to_tray: true, auto_start_show_window: false, mini_window: 0, mini_layout: "row".into(),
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

/// 统一的 settings.json 路径（与 PowerShell v1.5 一致）
pub fn settings_path() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|p| std::path::PathBuf::from(p).join("ClevoHelper/settings.json"))
        .unwrap_or_else(|| std::path::PathBuf::from("settings.json"))
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        if let Ok(txt) = std::fs::read_to_string(path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt) {
                if !has_case_duplicate_keys(&val) {
                    if let Ok(mut s) = serde_json::from_value::<Self>(val) {
                        s.sanitize();
                        return s;
                    }
                }
            }
        }
        Self::default()
    }
    /// 统一保存为 v1.5 PowerShell 原生 PascalCase 格式：
    /// 既不产生大小写重复键（PowerShell ConvertFrom-Json 会报错），
    /// 又能让 Rust v2.0 通过 serde alias 无损读取，回滚/前进双向兼容。
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = self.to_canonical_string()?;
        if std::fs::read_to_string(path).ok().as_deref() == Some(text.as_str()) {
            return Ok(()); // 内容未变，跳过无谓磁盘写入
        }
        if let Some(p) = path.parent() { let _ = std::fs::create_dir_all(p); }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, &text).map_err(|e| format!("写入临时设置失败：{}", e))?;
        if path.exists() {
            if let Err(e) = std::fs::remove_file(path) {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("替换旧设置失败：{}", e));
            }
        }
        if let Err(e) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("原子替换设置失败：{}", e));
        }
        Ok(())
    }

    /// 序列化为唯一 PascalCase 键的规范 JSON（v1.5 PowerShell 可直接读取，无大小写重复键）
    pub fn to_canonical_string(&self) -> Result<String, String> {
        let mut v = serde_json::to_value(self).map_err(|e| e.to_string())?;
        if let Some(obj) = v.as_object_mut() {
            let keys: Vec<(String, serde_json::Value)> = obj.iter()
                .map(|(k, val)| (pascal_case(k), val.clone())).collect();
            obj.clear();
            for (k, val) in keys { obj.insert(k, val); }
        }
        serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
    }
    pub fn sanitize(&mut self) {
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
    fn mixed_case_duplicate_keys_are_rejected() {
        let p = tmp_path("dupkeys");
        std::fs::write(&p, r#"{"Theme":"light","theme":"dark"}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!(s.theme, "dark"); // 默认（拒绝损坏文件）
        assert!(super::has_case_duplicate_keys(&serde_json::json!({"Theme":1,"theme":2})));
        assert!(!super::has_case_duplicate_keys(&serde_json::json!({"Theme":1,"MiniOpacity":2})));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn canonical_json_has_no_case_duplicate_keys() {
        let s = Settings::default();
        let txt = s.to_canonical_string().unwrap();
        let val: serde_json::Value = serde_json::from_str(&txt).unwrap();
        assert!(!super::has_case_duplicate_keys(&val));
        assert!(txt.contains("\"Theme\": \"dark\""));
    }

    #[test]
    fn settings_path_uses_localappdata_or_relative_fallback() {
        let p = super::settings_path();
        assert!(p.file_name().map(|n| n == "settings.json").unwrap_or(false));
        assert!(p.to_string_lossy().contains("ClevoHelper"));
    }

    #[test]
    fn save_is_atomic_and_cleans_temp_file() {
        let p = tmp_path("atomic");
        let mut s = Settings::default();
        s.save(&p).unwrap();
        s.theme = "light".into();
        s.save(&p).unwrap();
        let loaded = Settings::load(&p);
        assert_eq!(loaded.theme, "light");
        assert!(!p.with_extension("json.tmp").exists());
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn save_skips_unchanged_content() {
        let p = tmp_path("skip");
        let s = Settings::default();
        s.save(&p).unwrap();
        let before = std::fs::metadata(&p).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        s.save(&p).unwrap();
        let after = std::fs::metadata(&p).unwrap().modified().unwrap();
        assert_eq!(before, after);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn fan_curve_roundtrips_in_pascal_case() {
        let p = tmp_path("curve");
        let mut s = Settings::default();
        s.fan_curve = Some(serde_json::json!({ "t2": 65, "d2": 50, "t3": 90, "d3": 70 }));
        s.save(&p).unwrap();
        let txt = std::fs::read_to_string(&p).unwrap();
        assert!(txt.contains("\"FanCurve\""));
        let loaded = Settings::load(&p);
        assert_eq!(loaded.fan_curve.unwrap()["t2"], 65);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn default_watchers_contain_one_rule() {
        let s = Settings::default();
        assert_eq!(s.watchers.as_array().map(|a| a.len()), Some(1));
        assert!(!s.auto_switch);
        assert!(s.start_to_tray);
        assert!(!s.auto_start_show_window);
    }

    #[test]
    fn autostart_show_window_roundtrips() {
        let p = tmp_path("autostart_show");
        let mut s = Settings::default();
        s.auto_start_show_window = true;
        s.save(&p).unwrap();
        let loaded = Settings::load(&p);
        assert!(loaded.auto_start_show_window);
        let _ = std::fs::remove_file(&p);
    }
}

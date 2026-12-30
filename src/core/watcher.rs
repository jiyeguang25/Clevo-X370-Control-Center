//! 声明式自动规则引擎（默认关闭；冷却期 30s；所有动作经串行写队列）。

use crossbeam_channel::Sender;
use std::time::{Duration, Instant};

use crate::core::telemetry::TelemetrySnapshot;
use crate::core::worker::{WriteCommand, WriteKind};

pub struct WatcherEngine {
    tx: Sender<WriteCommand>,
    last_fired: std::collections::HashMap<String, Instant>,
}

/// 规则合法性：条件/阈值范围/动作均需在白名单内
fn valid_rule(when: &str, threshold: f64, action: &str) -> bool {
    let threshold_ok = match when {
        "cpu_temp>" | "cpu_temp<" => (0.0..=125.0).contains(&threshold),
        "cpu_watts>" => (0.0..=500.0).contains(&threshold),
        "battery<" => (0.0..=100.0).contains(&threshold),
        _ => false,
    };
    let action_ok = matches!(action, "boost" | "power-saver" | "performance");
    threshold_ok && action_ok && threshold.is_finite()
}

impl WatcherEngine {
    pub fn new(tx: Sender<WriteCommand>) -> Self {
        Self { tx, last_fired: std::collections::HashMap::new() }
    }

    /// 解析 settings.watchers 中的规则：[{"when":"cpu_temp>","value":90,"action":"boost"}]
    /// 返回本轮触发的规则说明，供 UI 状态胶囊记录（无 OSD）。
    pub fn tick(&mut self, enabled: bool, snap: &TelemetrySnapshot, rules: &serde_json::Value) -> Vec<String> {
        let mut fired = Vec::new();
        if !enabled { return fired; }
        let Some(arr) = rules.as_array() else { return fired };
        for rule in arr {
            let Some(when) = rule.get("when").and_then(|v| v.as_str()) else { continue };
            let Some(threshold) = rule.get("value").and_then(|v| v.as_f64()) else { continue };
            let Some(action) = rule.get("action").and_then(|v| v.as_str()) else { continue };
            if !valid_rule(when, threshold, action) { continue; }
            let actual = match when {
                "cpu_temp>" => snap.cpu_temp.unwrap_or(0.0),
                "cpu_temp<" => -snap.cpu_temp.unwrap_or(0.0),
                "cpu_watts>" => snap.cpu_watts.unwrap_or(0.0),
                "battery<" => snap.battery_percent.unwrap_or(100.0),
                _ => continue,
            };
            let hit = if when.ends_with('<') { actual < -threshold } else { actual > threshold };
            if !hit { continue; }
            let key = format!("{}:{}:{}", when, threshold, action);
            if self.last_fired.get(&key).map(|t| t.elapsed() < Duration::from_secs(30)).unwrap_or(false) { continue; }
            let cmd = match action {
                "boost" => WriteCommand { kind: WriteKind::Boost, mode: 1, frame: vec![], label: "watcher-boost".into() },
                "power-saver" => WriteCommand { kind: WriteKind::Power, mode: 1, frame: vec![], label: "watcher-power".into() },
                "performance" => WriteCommand { kind: WriteKind::Power, mode: 2, frame: vec![], label: "watcher-power".into() },
                _ => continue,
            };
            let desc = match action {
                "boost" => "强冷 15s（自动还原）",
                "power-saver" => "省电模式",
                "performance" => "性能模式",
                _ => continue,
            };
            if self.tx.send(cmd).is_ok() {
                self.last_fired.insert(key, Instant::now());
                fired.push(format!("自动规则触发：{} {} → {}（30s 冷却）", when, threshold, desc));
            }
        }
        fired
    }
}

#[cfg(test)]
mod tests {
    use super::WatcherEngine;
    use crate::core::telemetry::TelemetrySnapshot;
    use crate::core::worker::{WriteCommand, WriteKind};
    use crossbeam_channel::unbounded;
    use serde_json::json;

    fn snap_with_cpu_temp(v: f64) -> TelemetrySnapshot {
        let mut s = TelemetrySnapshot::empty();
        s.cpu_temp = Some(v);
        s
    }

    #[test]
    fn rule_whitelist_rejects_bad_thresholds() {
        assert!(super::valid_rule("cpu_temp>", 92.0, "boost"));
        assert!(super::valid_rule("battery<", 20.0, "power-saver"));
        assert!(!super::valid_rule("cpu_temp>", 999.0, "boost"));
        assert!(!super::valid_rule("battery<", -5.0, "boost"));
        assert!(!super::valid_rule("cpu_temp>", 92.0, "reboot"));
        assert!(!super::valid_rule("cpu_temp>", f64::NAN, "boost"));
    }

    #[test]
    fn disabled_engine_never_fires() {
        let (tx, rx) = unbounded::<WriteCommand>();
        let mut w = WatcherEngine::new(tx);
        let rules = json!([{"when": "cpu_temp>", "value": 90, "action": "boost"}]);
        let fired = w.tick(false, &snap_with_cpu_temp(98.0), &rules);
        assert!(fired.is_empty());
        assert!(rx.is_empty());
    }

    #[test]
    fn threshold_rule_fires_once_then_cools_down() {
        let (tx, rx) = unbounded::<WriteCommand>();
        let mut w = WatcherEngine::new(tx);
        let rules = json!([{"when": "cpu_temp>", "value": 92, "action": "boost"}]);
        let snap = snap_with_cpu_temp(94.0);
        let first = w.tick(true, &snap, &rules);
        assert_eq!(first.len(), 1);
        assert!(first[0].contains("自动规则触发"));
        let cmd = rx.recv().unwrap();
        assert_eq!(cmd.kind, WriteKind::Boost);
        assert_eq!(cmd.mode, 1);
        assert!(w.tick(true, &snap, &rules).is_empty());
        assert!(rx.is_empty());
    }

    #[test]
    fn below_threshold_does_not_fire() {
        let (tx, rx) = unbounded::<WriteCommand>();
        let mut w = WatcherEngine::new(tx);
        let rules = json!([{"when": "cpu_temp>", "value": 92, "action": "boost"}]);
        assert!(w.tick(true, &snap_with_cpu_temp(80.0), &rules).is_empty());
        assert!(rx.is_empty());
    }

    #[test]
    fn invalid_rules_are_ignored_safely() {
        let (tx, rx) = unbounded::<WriteCommand>();
        let mut w = WatcherEngine::new(tx);
        let snap = snap_with_cpu_temp(98.0);
        assert!(w.tick(true, &snap, &json!({})).is_empty());
        assert!(w.tick(true, &snap, &json!([{"when": "unknown", "value": 1, "action": "boost"}])).is_empty());
        assert!(w.tick(true, &snap, &json!([{"when": "cpu_temp>", "value": 1, "action": "unknown"}])).is_empty());
        assert!(rx.is_empty());
    }
}



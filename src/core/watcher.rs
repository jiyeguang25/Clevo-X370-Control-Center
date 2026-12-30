//! 声明式自动规则引擎（默认关闭；冷却期 30s；所有动作经串行写队列）。

use crossbeam_channel::Sender;
use std::time::{Duration, Instant};

use crate::core::telemetry::TelemetrySnapshot;
use crate::core::worker::{WriteCommand, WriteKind};

pub struct WatcherEngine {
    tx: Sender<WriteCommand>,
    last_fired: std::collections::HashMap<String, Instant>,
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



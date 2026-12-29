//! 声明式自动规则引擎（默认关闭，冷却期生效，全部经串行写队列）。

use crossbeam_channel::Sender;
use std::time::Instant;
use crate::core::worker::{LastWriteResult, WriteCommand, WriteKind};

pub struct WatcherEngine {
    tx: Sender<WriteCommand>,
    last: Arc<Mutex<Option<LastWriteResult>>>,
    last_fired: std::collections::HashMap<String, Instant>,
}

use std::sync::{Arc, Mutex};

impl WatcherEngine {
    pub fn new(tx: Sender<WriteCommand>, last: Arc<Mutex<Option<LastWriteResult>>>) -> Self {
        Self { tx, last, last_fired: std::collections::HashMap::new() }
    }
    pub fn tick(&mut self, _enabled: bool) {
        if !_enabled { return; }
        // Phase 4 接入 telemetry/power/foreground 谓词解析；所有动作经 self.tx 串行入队
    }
}

//! 主窗口 UI 状态（与硬件遥测快照同步；所有写操作经 Worker 串行队列）。

use std::time::Instant;
use crate::core::settings::Settings;
use crate::core::telemetry::TelemetrySnapshot;

#[derive(Debug, Clone)]
pub struct MainState {
    pub tab: usize,        // 0 仪表盘 / 1 灯效与外设 / 2 电池与系统
    pub dash_seg: usize,   // 0 风扇曲线 / 1 显卡模式 / 2 存储与亮度
    pub dark: bool,
    pub status_expanded: bool,
    pub status_text: String,
    pub status_log: Vec<String>,

    // 仪表盘
    pub power_mode: i32,
    pub fan_mode: i32,    // 0 自动 / 1 最大 / 2 自定义
    pub scene: i32,
    pub auto_switch: bool,
    pub power_plan: i32,  // 0 节能 / 1 平衡 / 2 高性能
    pub refresh_hz: i32,
    pub gpu_mode: i32,    // 0 核显 / 1 独显 / 2 动态
    pub t2: i32, pub d2: i32, pub t3: i32, pub d3: i32,
    pub curve_preset: i32,
    pub brightness: i32,

    // 灯效与外设
    pub led_mode: i32,    // 0 关闭 / 1 静态 / 2 波动 / 3 呼吸 / 4 循环
    pub led_rgb: [u8; 3],
    pub led_saved: [u8; 3],
    pub led_swatch: i32,
    pub led_dir: i32,     // 0 右 / 1 左 / 2 上 / 3 下
    pub led_bright: i32,  // 0 暗 / 1 中 / 2 亮
    pub led_speed: i32,   // 0 慢 / 1 中 / 2 快
    pub test_blink_until: Option<Instant>,
    pub dev_toggles: [bool; 5],

    // 电池与系统
    pub charge_mode: i32, // 0 最大电量 / 1 推荐 / 2 自定义
    pub charge_start: i32,
    pub charge_stop: i32,
    pub trip_charge: bool,
    pub sys_toggles: [bool; 9],
    pub runtime_sec: u64,
    pub log_kb: u64,
}

impl Default for MainState {
    fn default() -> Self {
        Self {
            tab: 0, dash_seg: 0, dark: true, status_expanded: false,
            status_text: "键盘灯 · 波动 色彩虹（多色）".into(),
            status_log: vec!["ClevoHelper Rust v7.0 已就绪 · X370SN 守卫通过".into()],
            power_mode: 2, fan_mode: 2, scene: -1, auto_switch: false,
            power_plan: 2, refresh_hz: 240, gpu_mode: 1,
            t2: 60, d2: 45, t3: 85, d3: 60, curve_preset: 3, brightness: 63,
            led_mode: 2, led_rgb: [0, 0, 0], led_saved: [0, 0, 0], led_swatch: 0,
            led_dir: 0, led_bright: 1, led_speed: 1, test_blink_until: None,
            dev_toggles: [true, true, false, false, true],
            charge_mode: 1, charge_start: 70, charge_stop: 80, trip_charge: false,
            sys_toggles: [false, true, true, false, true, true, false, false, false],
            runtime_sec: 15, log_kb: 820,
        }
    }
}

impl MainState {
    pub fn from_settings(s: &Settings) -> Self {
        let mut st = Self::default();
        st.dark = s.theme == "dark";
        st
    }

    pub fn sync_from_snapshot(&mut self, snap: &TelemetrySnapshot) {
        self.power_mode = snap.power_mode;
        self.gpu_mode = match snap.gpu_mode { 0 => 0, 1 => 2, _ => 1 };
        if snap.runtime_t.len() >= 4 && snap.runtime_raw.len() >= 4 {
            let snap5 = |v: u8| -> i32 { ((v as i32 + 2) / 5 * 5).clamp(45, 95) };
            let pct = |v: u8| -> i32 { ((v as f64 / 255.0 * 100.0).round() as i32).clamp(20, 100) };
            let mut t2 = snap5(snap.runtime_t[1]);
            let mut t3 = snap5(snap.runtime_t[2]);
            let d2 = pct(snap.runtime_raw[1]);
            let d3 = pct(snap.runtime_raw[2]).max(d2);
            if t3 <= t2 { t3 = (t2 + 5).min(95); }
            self.t2 = t2; self.d2 = d2; self.t3 = t3; self.d3 = d3;
            let _ = &mut t2;
        }
        self.charge_start = snap.charger_start.clamp(40, 95);
        self.charge_stop = snap.charger_stop.clamp(60, 100);
        self.trip_charge = snap.charger_enabled;
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        self.status_text = msg.clone();
        self.status_log.insert(0, msg);
        self.status_log.truncate(12);
    }

    /// block 14 仅写 T2/D2、T3/D3 中间两节点，全零防呆由 Worker 保证
    pub fn curve_frame(&self) -> Vec<u8> {
        let mut f = vec![0u8; 256];
        f[0] = 41; f[16] = 40; f[17] = 71;
        f[18] = self.t2 as u8;
        f[19] = (self.d2 as f64 / 100.0 * 255.0).round() as u8;
        f[20] = self.t3 as u8;
        f[21] = (self.d3 as f64 / 100.0 * 255.0).round() as u8;
        f[22] = 100; f[23] = 255;
        f
    }

    /// 7 字节 HID feature report
    pub fn led_frame(&self, rgb: [u8; 3]) -> [u8; 7] {
        let _ = self;
        [0xCC, 0x01, rgb[0], rgb[1], rgb[2], (self.led_bright * 5).clamp(0, 10) as u8, 0x00]
    }
}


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
    pub last_write_ok: Option<bool>,

    // 仪表盘
    pub power_mode: i32,
    pub fan_mode: i32,    // 0 自动 / 1 最大 / 2 自定义
    pub scene: i32,
    pub auto_switch: bool,
    pub power_plan: i32,  // 0 节能 / 1 平衡 / 2 高性能
    pub gpu_mode: i32,    // 当前生效：0 核显 / 1 独显 / 2 动态 / 3 混合 / -1 未知
    pub gpu_staged: Option<i32>, // 本会话暂存的 pre-boot 模式（重启后生效）
    pub t2: i32, pub d2: i32, pub t3: i32, pub d3: i32,
    pub curve_preset: i32,
    pub curve_dirty: bool,
    pub curve_last_edit_at: Option<std::time::Instant>,
    pub brightness: i32,
    pub bright_edit_at: Option<std::time::Instant>,

    // 灯效与外设
    pub led_mode: i32,    // 0 关闭 / 1 静态 / 2 波动 / 3 呼吸 / 4 循环
    pub led_rgb: [u8; 3],
    pub led_swatch: i32,
    pub led_dir: i32,     // 0 右 / 1 左 / 2 上 / 3 下
    pub led_bright: i32,  // 0 暗 / 1 中 / 2 亮
    pub led_speed: i32,   // 0 慢 / 1 中 / 2 快
    pub test_blink_until: Option<Instant>,
    pub dev_toggles: [bool; 5],
    pub dev_edit_at: Option<Instant>,

    // 电池与系统
    pub charge_mode: i32, // 0 最大电量 / 1 推荐 / 2 自定义
    pub charge_start: i32,
    pub charge_stop: i32,
    pub trip_charge: bool,
    pub sys_toggles: [bool; 9],
    pub runtime_sec: u64,
    pub log_kb: u64,
    pub exit_requested: bool,
    pub mini_open_request: Option<bool>,
    pub power_edit_at: Option<std::time::Instant>,
    pub fan_edit_at: Option<std::time::Instant>,
    pub trip_edit_at: Option<std::time::Instant>,
    pub curve_confirmed_at: Option<std::time::Instant>,
    pub curve_selected: Option<usize>,
    pub led_preset: i32,
}

impl Default for MainState {
    fn default() -> Self {
        Self {
            tab: 0, dash_seg: 0, dark: true, status_expanded: false,
            status_text: "已就绪".into(),
    status_log: vec!["ClevoHelper v2.2.8 已就绪 · X370SN 守卫通过".into()],
            last_write_ok: None,
            power_mode: 2, fan_mode: 2, scene: -1, auto_switch: false,
            power_plan: 2, gpu_mode: 1, gpu_staged: None,
            t2: 60, d2: 45, t3: 85, d3: 60, curve_preset: 3, curve_dirty: false,
            curve_last_edit_at: None, brightness: 63, bright_edit_at: None,
            led_mode: 2, led_rgb: [255, 255, 255], led_swatch: -1,
            led_dir: 0, led_bright: 1, led_speed: 1, test_blink_until: None,
            dev_toggles: [true, true, false, false, true], dev_edit_at: None,
            charge_mode: 1, charge_start: 70, charge_stop: 80, trip_charge: false,
            sys_toggles: [false, true, true, false, true, true, false, false, false],
            runtime_sec: 15, log_kb: 820, exit_requested: false, mini_open_request: None,
            power_edit_at: None, fan_edit_at: None, trip_edit_at: None,
            curve_confirmed_at: None, curve_selected: None, led_preset: -1,
        }
    }
}

impl MainState {
    pub fn from_settings(s: &Settings) -> Self {
        let mut st = Self::default();
        st.dark = s.theme == "dark";
        if let Some(cfg) = &s.led {
            st.apply_led_config(cfg);
        }
        st.auto_switch = s.auto_switch;
        st.sys_toggles[0] = crate::core::os::autostart_enabled();
        st.sys_toggles[1] = s.start_to_tray;
        st.sys_toggles[4] = s.auto_start_show_window;
        st.sys_toggles[3] = s.idle_auto != 0;
        st.sys_toggles[5] = s.mini_drawer != 0;
        st.sys_toggles[2] = s.mini_window != 0;
        st.sys_toggles[6] = s.hotkeys.get("Enabled").and_then(|v| v.as_i64()).unwrap_or(0) == 1;
        if let Some(fc) = &s.fan_curve {
            let snap5 = |v: i32| -> i32 { ((v + 2) / 5 * 5).clamp(45, 95) };
            let snap_pct = |v: i32| -> i32 { ((v + 2) / 5 * 5).clamp(20, 100) };
            if let (Some(t2), Some(d2), Some(t3), Some(d3)) = (
                fc.get("t2").or_else(|| fc.get("T2")).and_then(|v| v.as_i64()),
                fc.get("d2").or_else(|| fc.get("D2")).and_then(|v| v.as_i64()),
                fc.get("t3").or_else(|| fc.get("T3")).and_then(|v| v.as_i64()),
                fc.get("d3").or_else(|| fc.get("D3")).and_then(|v| v.as_i64()),
            ) {
                st.t2 = snap5(t2 as i32); st.d2 = snap_pct(d2 as i32);
                st.t3 = snap5(t3 as i32); st.d3 = snap_pct(d3 as i32);
                if st.t3 <= st.t2 { st.t3 = (st.t2 + 5).min(95); }
                if st.d3 < st.d2 { st.d3 = st.d2; }
                st.curve_dirty = true; // 保留用户上次编辑，不被首次快照覆盖
            }
        }
        st
    }

    pub fn apply_led_config(&mut self, cfg: &crate::core::settings::LedConfig) {
        self.led_mode = match cfg.mode.as_str() {
            "off" => 0, "static" => 1, "wave" => 2, "breath" => 3, _ => 4,
        };
        if cfg.use_custom { self.led_rgb = [cfg.r, cfg.g, cfg.b]; }
        self.led_swatch = if cfg.rainbow { -1 } else { cfg.color.clamp(-2, 5) };
        self.led_bright = cfg.bright.clamp(0, 2);
        self.led_speed = cfg.speed.clamp(0, 2);
        self.led_dir = cfg.dir.clamp(0, 3);
        self.led_preset = -1;
    }

    pub fn led_config(&self) -> crate::core::settings::LedConfig {
        crate::core::settings::LedConfig {
            mode: ["off", "static", "wave", "breath", "cycle"][self.led_mode.clamp(0, 4) as usize].into(),
            color: self.led_swatch,
            rainbow: self.led_swatch == -1,
            use_custom: self.led_swatch == -2,
            r: self.led_rgb[0], g: self.led_rgb[1], b: self.led_rgb[2],
            bright: self.led_bright, speed: self.led_speed,
            dir: self.led_dir,
        }
    }

    pub fn sync_from_snapshot(&mut self, snap: &TelemetrySnapshot) {
        // 用户刚点过电源/风扇时暂不被旧快照覆盖，避免写生效前高亮弹回
        let hold = std::time::Duration::from_secs(3);
        if self.power_edit_at.map(|t| t.elapsed() < hold).unwrap_or(false) {
            // 写入生效前保持用户选择的激活态
        } else {
            self.power_edit_at = None;
            self.power_mode = snap.power_mode;
        }
        if self.fan_edit_at.map(|t| t.elapsed() < hold).unwrap_or(false) {
            // 写入生效前保持用户选择的激活态
        } else {
            self.fan_edit_at = None;
            self.fan_mode = match snap.fan_mode { 0 => 0, 1 => 1, 6 => 2, _ => 2 };
        }
        // snap.gpu_mode 已是归一化后的当前生效模式，不能再做二次映射。
        self.gpu_mode = snap.gpu_mode;
        if !self.curve_dirty && snap.runtime_t.len() >= 4 && snap.runtime_raw.len() >= 4 {
            let snap5 = |v: u8| -> i32 { ((v as i32 + 2) / 5 * 5).clamp(45, 95) };
            let pct = |v: u8| -> i32 { ((v as f64 / 255.0 * 100.0).round() as i32).clamp(20, 100) };
            let t2 = snap5(snap.runtime_t[1]);
            let mut t3 = snap5(snap.runtime_t[2]);
            let d2 = (pct(snap.runtime_raw[1]) + 2) / 5 * 5;
            let d3 = ((pct(snap.runtime_raw[2]) + 2) / 5 * 5).max(d2);
            if t3 <= t2 { t3 = (t2 + 5).min(95); }
            self.t2 = t2; self.d2 = d2; self.t3 = t3; self.d3 = d3;
        }
        // 拖动/写入亮度期间不被秒级旧快照回填，否则滑杆会弹回、松手写回旧值
        if self.bright_edit_at.map(|t| t.elapsed() < std::time::Duration::from_secs(5)).unwrap_or(false) {
            // 等待 WMI 写入与下一次快照刷新
        } else {
            self.bright_edit_at = None;
            self.brightness = snap.brightness.unwrap_or(self.brightness);
        }
        self.charge_start = snap.charger_start.clamp(40, 95);
        self.charge_stop = snap.charger_stop.clamp(60, 100);
        // 自定义模式由用户点击保持，不被秒级快照覆盖回「推荐」
        if self.charge_mode != 2 {
            self.charge_mode = if snap.charger_enabled { 1 } else { 0 };
        }
        if self.trip_edit_at.map(|t| t.elapsed() < std::time::Duration::from_secs(3)).unwrap_or(false) {
            // 旅途满充写入生效前保持用户点击态
        } else {
            self.trip_edit_at = None;
            self.trip_charge = snap.charger_enabled && snap.charger_stop >= 100;
        }
        // 设备开关以系统/EC 实时读回为准；但用户刚点击后 3 秒内先保留目标态，
        // 避免写入尚未完成时被上一帧旧快照弹回。写入失败会在 runtime 中清除此保持。
        if self.dev_edit_at.map(|t| t.elapsed() < std::time::Duration::from_secs(3)).unwrap_or(false) {
            // 等待设备写入与下一次快照刷新
        } else {
            self.dev_edit_at = None;
            self.dev_toggles[0] = snap.touchpad_on.unwrap_or(self.dev_toggles[0]);
            self.dev_toggles[1] = snap.win_key;
            self.dev_toggles[2] = snap.fn_lock;
            self.dev_toggles[3] = snap.win_fn_swap;
            self.dev_toggles[4] = snap.numlock_on;
        }
    }

    /// 记录一次曲线写结果；仅在成功且不早于最后一次编辑时解锁
    pub fn confirm_curve_write(&mut self, at: std::time::Instant, ok: bool) {
        if ok {
            self.curve_confirmed_at = Some(at);
        }
        let confirmed = self.curve_confirmed_at.zip(self.curve_last_edit_at)
            .map(|(c, e)| c >= e).unwrap_or(false);
        if confirmed {
            self.curve_dirty = false;
        }
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        let msg = crate::core::os::redact_text(&msg.into(), "");
        if self.status_text == msg { return; } // 连续相同消息不重复入日志
        self.status_text = msg.clone();
        self.status_log.insert(0, format!("[{}] {}", now_hhmmss(), msg));
        self.status_log.truncate(12);
    }

    /// 真实 256 字节 block-14 曲线帧（含斜率，仅 T2/D2、T3/D3 可调）
    pub fn curve_frame(&self) -> Vec<u8> {
        crate::core::protocol::build_curve_frame(self.t2, self.d2, self.t3, self.d3)
    }

    /// 按 v6.1 原厂协议构造完整 HID 7 字节帧序列（亮度/速度先行，清空后发效果）。
    pub fn led_reports(&self, rgb: [u8; 3]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut push = |cmd: u8, d0: u8, d1: u8, d2: u8, d3: u8| {
            out.extend_from_slice(&[0xCC, cmd, d0, d1, d2, d3, 0x00]);
        };
        let bright = [2u8, 6, 10][self.led_bright.clamp(0, 2) as usize];
        let speed = [1u8, 5, 10][self.led_speed.clamp(0, 2) as usize];
        // -1 才是彩虹（固件调色板）；-2 是自定义 HSV 纯色，必须走 0xA1 系列参数。
        let rainbow = self.led_swatch == -1;
        push(0x09, bright, speed, 0, 0); // CmdBrightSpeed 必须先发
        match self.led_mode {
            0 => push(0x00, 0x0C, 0, 0, 0), // ClearColor
            1 => {
                push(0x00, 0x0C, 0, 0, 0);
                for &key in LED_KEY_IDS.iter() {
                    let (r, g, b) = if rainbow {
                        let h = (key as f32 / 255.0) * 360.0;
                        let c = crate::ui::rgb::hsv_to_rgb(h, 1.0, 1.0);
                        (c[0], c[1], c[2])
                    } else { (rgb[0], rgb[1], rgb[2]) };
                    push(0x01, key, r, g, b);
                }
            }
            2 => {
                let base = if rainbow { 0x71u8 } else { 0xA1u8 };
                let dir = self.led_dir.clamp(0, 7) as u8;
                push(0x15, base + dir, rgb[0], rgb[1], rgb[2]); // WaveColor
            }
            3 => {
                let d0 = if rainbow { 0x00 } else { 0xAA };
                push(0x0A, d0, rgb[0], rgb[1], rgb[2]); // Breathe
            }
            _ => push(0x00, 0x02, 0, 0, 0), // SpectrumCycle
        }
        out
    }

    /// 完整原厂 AppSettings page 2 镜像（读-改-写，保留其它字节）
    pub fn led_mirror_frame(&self, base: &[u8]) -> Vec<u8> {
        let mode = ["off", "static", "wave", "breath", "cycle"][self.led_mode.clamp(0, 4) as usize];
        let bright = [2i32, 6, 10][self.led_bright.clamp(0, 2) as usize];
        let speed = [1i32, 5, 10][self.led_speed.clamp(0, 2) as usize];
        crate::core::protocol::patch_led_mirror(base, mode, self.led_rgb, bright, speed)
    }

    /// 2 秒白亮测试闪烁：ClearColor + 全键白（上层 2 秒后自动还原）
    pub fn led_test_reports(&self) -> Vec<u8> {
        let mut out = Vec::new();
        // 先临时拉满亮度（10/10）与中速，避免当前“暗”亮度下白闪几乎不可见；
        // 2 秒后上层会按用户当前设置重新下发亮度/速度/模式/颜色。
        out.extend_from_slice(&[0xCC, 0x09, 10, 5, 0, 0, 0]);
        out.extend_from_slice(&[0xCC, 0x00, 0x0C, 0, 0, 0, 0]);
        for &key in LED_KEY_IDS.iter() {
            out.extend_from_slice(&[0xCC, 0x01, key, 255, 255, 255, 0]);
        }
        out
    }
}

/// 原厂 6 行 × 20 列键位表（kbled.ps1 实测）
fn now_hhmmss() -> String {
    #[repr(C)]
    struct SystemTime { w_year: u16, w_month: u16, w_day_of_week: u16, w_day: u16,
        w_hour: u16, w_minute: u16, w_second: u16, w_milliseconds: u16 }
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetLocalTime(lpSystemTime: *mut SystemTime); }
    unsafe {
        let mut t = std::mem::zeroed::<SystemTime>();
        GetLocalTime(&mut t);
        format!("{:02}:{:02}:{:02}", t.w_hour, t.w_minute, t.w_second)
    }
}

pub const LED_KEY_IDS: &[u8] = &[
    0x00,0x01,0x02,0x03,0x04,0x05,0x06,0x07,0x08,0x09,0x0A,0x0B,0x0C,0x0D,0x0E,0x0F,0x10,0x11,0x12,0x13,
    0x20,0x21,0x22,0x23,0x24,0x25,0x26,0x27,0x28,0x29,0x2A,0x2B,0x2D,0x2E,0x2F,0x30,0x31,0x32,0x33,
    0x40,0x41,0x42,0x43,0x44,0x45,0x46,0x47,0x48,0x49,0x4A,0x4B,0x4C,0x4D,0x4E,0x50,0x51,0x52,0x53,
    0x60,0x61,0x62,0x63,0x64,0x65,0x66,0x67,0x68,0x69,0x6A,0x6B,0x6C,0x6E,0x6F,0x70,0x71,0x72,0x73,
    0x80,0x82,0x83,0x84,0x85,0x86,0x87,0x88,0x89,0x8A,0x8B,0x8C,0x8D,0x8E,0x8F,0x90,0x91,0x92,0x93,
    0xA0,0xA1,0xA2,0xA3,0xA4,0xA5,0xA6,0xA8,0xA9,0xAA,0xAB,0xAC,0xAD,0xAE,0xAF,0xB0,0xB1,0xB2,0xB3,
];

#[cfg(test)]
mod tests {
    use super::MainState;
    use crate::core::settings::LedConfig;
    use crate::core::telemetry::TelemetrySnapshot;
    use std::time::Instant;

    #[test]
    fn log_redacts_user_paths_and_emails() {
        let mut st = MainState::default();
        st.log(r"诊断包已导出 C:\Users\yeguang\AppData\Local\ClevoHelper\artifacts\diagnostics.json yeguang225@outlook.com");
        assert!(!st.status_text.contains("yeguang"), "got: {}", st.status_text);
        assert!(!st.status_text.contains("outlook.com"));
        assert!(st.status_text.contains("[REDACTED-USER]"));
        assert!(st.status_text.contains("[REDACTED-MAIL]"));
    }

    #[test]
    fn log_suppresses_consecutive_duplicates() {
        let mut st = MainState::default();
        st.log("重复消息");
        st.log("重复消息");
        assert_eq!(st.status_log.len(), 2); // 初始就绪行 + 1 条新消息
        st.log("另一条");
        st.log("重复消息");
        assert_eq!(st.status_log.len(), 4);
    }

    #[test]
    fn log_keeps_latest_twelve_timestamped_entries() {
        let mut st = MainState::default();
        for i in 0..20 { st.log(format!("事件 {}", i)); }
        assert_eq!(st.status_log.len(), 12);
        assert!(st.status_log[0].starts_with('['));
        assert!(st.status_log[0].contains("事件 19"));
        assert_eq!(st.status_text, "事件 19");
    }

    #[test]
    fn custom_led_color_roundtrips_without_becoming_rainbow() {
        let mut st = MainState::default();
        st.led_swatch = -2;
        st.led_rgb = [232, 60, 60];
        let cfg = st.led_config();
        assert!(!cfg.rainbow);
        assert!(cfg.use_custom);
        assert_eq!(cfg.color, -2);
        let mut restored = MainState::default();
        restored.apply_led_config(&cfg);
        assert_eq!(restored.led_swatch, -2);
        assert_eq!(restored.led_rgb, [232, 60, 60]);
    }

    #[test]
    fn led_reports_are_seven_byte_frames_with_valid_header() {
        let st = MainState::default();
        let reports = st.led_reports([232, 60, 60]);
        assert!(reports.len() >= 7 && reports.len() % 7 == 0);
        for chunk in reports.chunks_exact(7) {
            assert_eq!(chunk[0], 0xCC);
            assert_eq!(chunk[6], 0x00);
        }
        assert_eq!(&reports[0..7], &[0xCC, 0x09, 6, 5, 0, 0, 0]);
    }

    #[test]
    fn test_blink_reports_are_all_white() {
        let st = MainState::default();
        let reports = st.led_test_reports();
        assert_eq!(reports.len() % 7, 0);
        assert_eq!(&reports[0..7], &[0xCC, 0x09, 10, 5, 0, 0, 0]);
        let mut white_keys = 0;
        for chunk in reports.chunks_exact(7) {
            assert_eq!(chunk[0], 0xCC);
            if chunk[1] == 0x01 && chunk[3] == 255 && chunk[4] == 255 && chunk[5] == 255 {
                white_keys += 1;
            }
        }
        assert_eq!(white_keys, super::LED_KEY_IDS.len());
    }

    #[test]
    fn from_settings_restores_all_persisted_switches() {
        let mut s = crate::core::settings::Settings::default();
        s.mini_window = 1;
        s.hotkeys = serde_json::json!({ "Enabled": 1 });
        s.auto_switch = true;
        s.idle_auto = 1;
        s.mini_drawer = 1;
        s.theme = "light".into();
        let st = MainState::from_settings(&s);
        assert!(!st.dark);
        assert!(st.auto_switch);
        assert!(st.sys_toggles[2]);
        assert!(st.sys_toggles[3]);
        assert!(st.sys_toggles[5]);
        assert!(st.sys_toggles[6]);
    }

    #[test]
    fn from_settings_clamps_invalid_fan_curve() {
        let mut s = crate::core::settings::Settings::default();
        s.fan_curve = Some(serde_json::json!({ "t2": 90, "d2": 80, "t3": 60, "d3": 30 }));
        let st = MainState::from_settings(&s);
        assert!(st.curve_dirty);
        assert!(st.t3 > st.t2);
        assert!(st.d3 >= st.d2);
        assert!(st.t2 <= 95 && st.t3 <= 95);
    }

    #[test]
    fn led_config_clamps_fields() {
        let mut st = MainState::default();
        let cfg = LedConfig {
            mode: "wave".into(), color: 99, rainbow: false, use_custom: true,
            r: 1, g: 2, b: 3, bright: 50, speed: -5, dir: 99,
        };
        st.apply_led_config(&cfg);
        assert_eq!(st.led_mode, 2);
        assert_eq!(st.led_swatch, 5);
        assert_eq!(st.led_bright, 2);
        assert_eq!(st.led_speed, 0);
        assert_eq!(st.led_rgb, [1, 2, 3]);
        assert_eq!(st.led_dir, 3);
    }

    #[test]
    fn led_wave_direction_changes_hid_parameter() {
        let mut st = MainState::default();
        st.led_mode = 2;
        st.led_swatch = -2;
        st.led_rgb = [10, 20, 30];
        for dir in 0..4 {
            st.led_dir = dir;
            let reports = st.led_reports(st.led_rgb);
            // 第 0 帧是亮度/速度，第 1 帧是 WaveColor：[CC 15 param R G B 00]
            assert_eq!(reports[7], 0xCC);
            assert_eq!(reports[8], 0x15);
            assert_eq!(reports[9], 0xA1 + dir as u8);
        }
        st.led_swatch = -1; // 彩虹走固件调色板 0x71+dir
        st.led_dir = 2;
        let rainbow = st.led_reports(st.led_rgb);
        assert_eq!(rainbow[9], 0x73);
    }

    #[test]
    fn brightness_edit_is_not_overwritten_by_stale_snapshot() {
        let mut st = MainState::default();
        let mut snap = TelemetrySnapshot::empty();
        snap.brightness = Some(72);
        st.brightness = 30;
        st.bright_edit_at = Some(Instant::now());
        st.sync_from_snapshot(&snap);
        assert_eq!(st.brightness, 30);
        st.bright_edit_at = None;
        st.sync_from_snapshot(&snap);
        assert_eq!(st.brightness, 72);
    }

    #[test]
    fn gpu_sync_keeps_active_dgpu_and_pending_stage_separate() {
        let mut st = MainState::default();
        let mut snap = TelemetrySnapshot::empty();
        snap.gpu_mode = 1; // 归一化后的 dGPU 独显
        st.gpu_staged = Some(2); // 本会话暂存动态，但当前仍是独显
        st.sync_from_snapshot(&snap);
        assert_eq!(st.gpu_mode, 1);
        assert_eq!(st.gpu_staged, Some(2));
    }

    #[test]
    fn device_toggle_edit_holds_until_write_settles() {
        let mut st = MainState::default();
        let mut snap = TelemetrySnapshot::empty();
        snap.numlock_on = false;
        st.dev_toggles[4] = true;
        st.dev_edit_at = Some(Instant::now());
        st.sync_from_snapshot(&snap);
        assert!(st.dev_toggles[4]);
        st.dev_edit_at = None;
        st.sync_from_snapshot(&snap);
        assert!(!st.dev_toggles[4]);
    }

    #[test]
    fn power_edit_hold_prevents_stale_snapshot_override() {
        let mut st = MainState::default();
        st.power_edit_at = Some(Instant::now());
        st.power_mode = 2;
        let mut snap = TelemetrySnapshot::empty();
        snap.power_mode = 1;
        st.sync_from_snapshot(&snap);
        assert_eq!(st.power_mode, 2);
        assert!(st.power_edit_at.is_some());
        st.power_edit_at = Some(Instant::now() - std::time::Duration::from_secs(5));
        st.sync_from_snapshot(&snap);
        assert_eq!(st.power_mode, 1);
        assert!(st.power_edit_at.is_none());
    }

    #[test]
    fn curve_confirmation_respects_edit_timestamp() {
        let mut st = MainState::default();
        let t0 = Instant::now();
        st.curve_dirty = true;
        st.curve_last_edit_at = Some(t0 + std::time::Duration::from_secs(2));
        st.confirm_curve_write(t0 + std::time::Duration::from_secs(1), true);
        assert!(st.curve_dirty);
        st.confirm_curve_write(t0 + std::time::Duration::from_secs(3), true);
        assert!(!st.curve_dirty);
    }

    #[test]
    fn curve_dirty_prevents_snapshot_overwrite() {
        let mut st = MainState::default();
        st.t2 = 65; st.d2 = 55; st.t3 = 90; st.d3 = 70;
        st.curve_dirty = true;
        let mut snap = TelemetrySnapshot::empty();
        snap.runtime_t = vec![40, 60, 80, 100];
        snap.runtime_raw = vec![71, 115, 165, 255];
        st.sync_from_snapshot(&snap);
        assert_eq!((st.t2, st.d2, st.t3, st.d3), (65, 55, 90, 70));
    }
}

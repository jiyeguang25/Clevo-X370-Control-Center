//! 不可变遥测快照 + 1 秒后台采样线程，主窗口与托盘小窗共享同一份 Arc<Mutex<TelemetrySnapshot>>。
//! 真实数据来源：DCHU block 12/13 + AppSettings page 1/2/4 + cmd4 0x1E/0x15 + PDH + NVML + Win32。

use serde::Serialize;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use super::dchu::Dchu;
use super::nvml::{sample_gpu, Nvml};
use super::os;
use super::pdh::PdhCounters;
use super::protocol::{self, duty_raw_to_pct, fan_raw_to_rpm};
use super::smoother::Smoother;

#[derive(Debug, Clone, Serialize)]
pub struct TelemetrySnapshot {
    pub cpu_temp: Option<f64>, pub gpu_temp: Option<f64>,
    pub cpu_util: Option<f64>, pub gpu_util: Option<f64>,
    pub cpu_mhz: Option<f64>, pub gpu_mhz: Option<f64>,
    pub cpu_watts: Option<f64>, pub gpu_watts: Option<f64>,
    pub cpu_fan_rpm: Option<f64>, pub gpu_fan_rpm: Option<f64>,
    pub cpu_fan_duty: Option<f64>, pub gpu_fan_duty: Option<f64>,
    pub total_ram_mb: u32, pub ram_free_mb: u32,
    pub battery_percent: Option<f64>, pub on_ac: bool,
    pub power_mode: i32, pub fan_mode: i32, pub gpu_mode: i32,
    pub fan_offset: i32, pub turbo_fan: i32, pub ac_power_mode: i32,
    pub charger_enabled: bool, pub charger_start: i32, pub charger_stop: i32,
    pub charge_start_options: Vec<i32>, pub charge_stop_options: Vec<i32>,
    pub gpu_supported_mask: i32, pub led_effect: i32, pub led_mirror: Vec<u8>,
    pub fn_lock: bool, pub win_key: bool, pub win_fn_swap: bool,
    pub touchpad_on: Option<bool>, pub numlock_on: bool,
    pub brightness: Option<i32>, pub health_pct: f64, pub battery_wh: f64,
    pub battery_minutes: Option<u32>, pub pdh_ok: bool, pub nvml_ok: bool,
    pub runtime_t: Vec<u8>, pub runtime_raw: Vec<u8>,
    pub curve_health: Option<String>, pub err: Option<String>,
}

impl TelemetrySnapshot {
    pub fn empty() -> Self {
        Self {
            cpu_temp: None, gpu_temp: None, cpu_util: None, gpu_util: None,
            cpu_mhz: None, gpu_mhz: None, cpu_watts: None, gpu_watts: None,
            cpu_fan_rpm: None, gpu_fan_rpm: None, cpu_fan_duty: None, gpu_fan_duty: None,
            total_ram_mb: 0, ram_free_mb: 0, battery_percent: None, on_ac: true,
            power_mode: 2, fan_mode: 0, gpu_mode: 2,
            fan_offset: 0, turbo_fan: 0, ac_power_mode: 2,
            charger_enabled: true, charger_start: 70, charger_stop: 80,
            charge_start_options: vec![], charge_stop_options: vec![],
            gpu_supported_mask: 0, led_effect: 0, led_mirror: vec![],
            fn_lock: false, win_key: true, win_fn_swap: false,
            touchpad_on: None, numlock_on: true,
            brightness: None, health_pct: 0.0, battery_wh: 0.0, battery_minutes: None,
            pdh_ok: false, nvml_ok: false,
            runtime_t: vec![], runtime_raw: vec![],
            curve_health: None, err: None,
        }
    }

    /// --mock-stress 极值样本：100°C / 9999 RPM / 100% / 120.5 W / 电量 100%
    pub fn stress() -> Self {
        Self {
            cpu_temp: Some(100.0), gpu_temp: Some(100.0),
            cpu_util: Some(100.0), gpu_util: Some(100.0),
            cpu_mhz: Some(6000.0), gpu_mhz: Some(3000.0),
            cpu_watts: Some(120.5), gpu_watts: Some(250.5),
            cpu_fan_rpm: Some(9999.0), gpu_fan_rpm: Some(9999.0),
            cpu_fan_duty: Some(100.0), gpu_fan_duty: Some(100.0),
            total_ram_mb: 32768, ram_free_mb: 1000,
            battery_percent: Some(100.0), on_ac: true,
            power_mode: 2, fan_mode: 1, gpu_mode: 2,
            fan_offset: 0, turbo_fan: 0, ac_power_mode: 2,
            charger_enabled: true, charger_start: 70, charger_stop: 80,
            charge_start_options: vec![40, 50, 60, 70, 80, 95],
            charge_stop_options: vec![60, 70, 80, 90, 100],
            gpu_supported_mask: 0xF, led_effect: 7, led_mirror: vec![0u8; 256],
            fn_lock: false, win_key: true, win_fn_swap: false,
            touchpad_on: Some(true), numlock_on: true,
            brightness: Some(63), health_pct: 86.8, battery_wh: 63.3, battery_minutes: None,
            pdh_ok: true, nvml_ok: true,
            runtime_t: vec![40, 28, 60, 45, 85, 60, 100, 100],
            runtime_raw: vec![71, 115, 165, 255],
            curve_health: Some("ok".into()), err: None,
        }
    }
}

pub type SharedSnapshot = Arc<Mutex<TelemetrySnapshot>>;

#[derive(Default)]
struct GateState {
    main: bool,
    mini: bool,
}

/// 采样可见性门控：只有主面板或监控小窗至少一个真正可见时才采样。
/// 关闭页面时采样线程阻塞在 Condvar 上，不调用 DCHU / PDH / NVML / 亮度。
pub struct SamplingGate {
    state: Mutex<GateState>,
    cv: Condvar,
}

impl SamplingGate {
    pub fn new(main: bool, mini: bool) -> Self {
        Self {
            state: Mutex::new(GateState { main, mini }),
            cv: Condvar::new(),
        }
    }

    pub fn set_main(&self, visible: bool) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if s.main != visible {
            s.main = visible;
            self.cv.notify_all();
        }
    }

    pub fn set_mini(&self, visible: bool) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if s.mini != visible {
            s.mini = visible;
            self.cv.notify_all();
        }
    }

    pub fn is_active(&self) -> bool {
        let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.main || s.mini
    }

    /// 阻塞等待任一页面可见；超时返回当前状态，便于循环检查停止标志。
    pub fn wait_until_active(&self, poll: Duration) -> bool {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if s.main || s.mini {
                return true;
            }
            let (guard, timeout) = self.cv.wait_timeout(s, poll).unwrap_or_else(|e| e.into_inner());
            s = guard;
            if timeout.timed_out() {
                return s.main || s.mini;
            }
        }
    }

    pub fn wake(&self) {
        self.cv.notify_all();
    }
}

pub fn sample_snapshot_for_diag(
    dchu: &Dchu, pdh: &mut Option<PdhCounters>, nvml: Option<&Nvml>, health: (f64, f64),
) -> TelemetrySnapshot {
    let mut smoother = Smoother::new();
    let mut s = sample_real(dchu, &mut smoother, pdh, nvml, health);
    s.brightness = os::screen_brightness();
    s
}

/// EC 温度字节护栏：>125°C 视作传感器异常，显示 `--` 而非伪造高温
fn sane_ec_temp(raw: u8) -> Option<f64> {
    if raw <= 125 { Some(raw as f64) } else { None }
}

fn sample_real(dchu: &Dchu, smoother: &mut Smoother, pdh: &mut Option<PdhCounters>, nvml: Option<&Nvml>, health: (f64, f64)) -> TelemetrySnapshot {
    let mut s = TelemetrySnapshot::empty();
    let (batt, on_ac) = os::battery_state();
    let (total_ram, free_ram) = os::ram_mb();
    s.battery_percent = batt;
    s.on_ac = on_ac;
    s.total_ram_mb = total_ram;
    s.ram_free_mb = free_ram;
    s.numlock_on = os::numlock_on();
    s.touchpad_on = os::touchpad_enabled();
    s.health_pct = health.0;
    s.battery_wh = health.1;
    s.battery_minutes = os::battery_minutes_remaining();

    // DCHU block 12：真实温度/风扇（v6.1 逐字节解码）
    let b12 = dchu.get_buffer(12, 256);
    if b12.len() >= 41 {
        let u16be = |i: usize| -> u16 { (b12[i] as u16) * 256 + b12[i + 1] as u16 };
        let cpu_rpm = fan_raw_to_rpm(u16be(2)) as f64;
        let gpu_rpm = fan_raw_to_rpm(u16be(4)) as f64;
        s.cpu_fan_rpm = smoother.smooth_opt("cpuR", Some(cpu_rpm), 30.0);
        s.gpu_fan_rpm = smoother.smooth_opt("gpuR", Some(gpu_rpm), 30.0);
        s.cpu_temp = smoother.smooth_opt("cpuT", sane_ec_temp(b12[18]), 1.0);
        s.gpu_temp = smoother.smooth_opt("gpuT", sane_ec_temp(b12[21]), 1.0);
        s.cpu_fan_duty = Some(duty_raw_to_pct(b12[16]) as f64);
        s.gpu_fan_duty = Some(duty_raw_to_pct(b12[19]) as f64);
    } else {
        s.err = Some("EC block 12 读取失败".into());
    }

    // AppSettings page 4 [5]=FanMode [7]=FanOffset [8]=TurboFan；page 1 [1]=PowerMode [16]=ACPowerMode
    let p4 = dchu.read_app_settings(4, 0, 256);
    let p1 = dchu.read_app_settings(1, 0, 256);
    let p2 = dchu.read_app_settings(2, 0, 256);
    if p4.len() > 8 {
        s.fan_mode = p4[5] as i32;
        s.fan_offset = p4[7] as i32;
        s.turbo_fan = p4[8] as i32;
    }
    if p1.len() > 0x26 {
        s.power_mode = p1[1] as i32;
        s.ac_power_mode = p1[16] as i32;
        let kb = protocol::get_keyboard_setting(dchu);
        s.fn_lock = kb.fn_lock;
        s.win_key = kb.win_key;
        s.win_fn_swap = kb.win_fn_swap;
    }
    if p2.len() > 0x20 { s.led_effect = p2[0x20] as i32; s.led_mirror = p2; }

    // block 13 运行时曲线（验证与显示用）
    let b13 = dchu.get_buffer(13, 256);
    if b13.len() >= 24 {
        s.runtime_t = vec![b13[16], b13[18], b13[20], b13[22]];
        s.runtime_raw = vec![b13[17], b13[19], b13[21], b13[23]];
    }
    // FlexiCharger + GPU 有效模式
    let fc = protocol::get_flexi_charger(dchu);
    s.charger_enabled = fc.enabled;
    s.charger_start = fc.start;
    s.charger_stop = fc.stop;
    s.charge_start_options = fc.start_options;
    s.charge_stop_options = fc.stop_options;
    let (gpu_mode, mask) = protocol::get_gpu_active_mode(dchu);
    // 归一化为 UI 语义：0=核显 1=独显 2=动态 3=混合 -1=读取失败/未知
    s.gpu_mode = match gpu_mode { 1 => 0, 2 => 1, 3 => 3, 4 => 2, _ => -1 };
    s.gpu_supported_mask = mask;

    // CPU PDH（常驻 query）
    if pdh.is_none() { *pdh = PdhCounters::open(); }
    if let Some(c) = pdh.as_mut() {
        let (mhz, util, watts) = c.sample(2200.0);
        s.cpu_mhz = smoother.smooth_opt("cpuM", mhz, 10.0);
        s.cpu_util = smoother.smooth_opt("cpuU", util, 1.0);
        s.cpu_watts = smoother.smooth_opt("cpuW", watts, 1.0);
    }
    // GPU NVML / nvidia-smi
    let gs = sample_gpu(nvml);
    s.gpu_mhz = smoother.smooth_opt("gpuM", gs.mhz, 10.0);
    s.gpu_watts = smoother.smooth_opt("gpuW", gs.watts, 1.0);
    s.gpu_util = smoother.smooth_opt("gpuU", gs.util, 1.0);
    s.pdh_ok = pdh.is_some() && s.cpu_mhz.is_some();
    s.nvml_ok = nvml.is_some() || s.gpu_mhz.is_some() || s.gpu_watts.is_some() || s.gpu_util.is_some();

    s
}

pub fn start_sampler(
    dchu: Arc<Dchu>,
    shared: SharedSnapshot,
    stop: Arc<Mutex<bool>>,
    gate: Arc<SamplingGate>,
    mock_stress: bool,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        if mock_stress {
            *shared.lock().unwrap() = TelemetrySnapshot::stress();
            return;
        }
        let mut smoother = Smoother::new();
        let mut pdh: Option<PdhCounters> = None;
        let mut nvml: Option<Nvml> = None;
        let mut health: Option<(f64, f64)> = None;
        let mut last_health_try: Option<std::time::Instant> = None;
        let mut tick = 0u32;
        let mut fail_streak = 0u32;
        let mut active = false;
        let mut nvml_tried = false;
        loop {
            if *stop.lock().unwrap() { break; }
            if !gate.is_active() {
                if active {
                    active = false;
                    pdh = None;
                    nvml = None;
                    nvml_tried = false;
                }
                gate.wait_until_active(Duration::from_millis(500));
                continue;
            }
            if !active {
                active = true;
                smoother = Smoother::new();
                tick = 0;
                fail_streak = 0;
            }
            // 电池健康只在启动时查一次 WMI；若首次查询失败/返回 0，每 30 秒重试直到拿到真实值，
            // 避免整个运行期一直显示“健康度 -- / 容量 -- Wh”。
            let health_missing = health.map(|(h, w)| h <= 0.0 || w <= 0.0).unwrap_or(true);
            if health_missing
                && last_health_try.map(|t: std::time::Instant| t.elapsed() >= Duration::from_secs(30)).unwrap_or(true)
            {
                last_health_try = Some(std::time::Instant::now());
                let (h, w) = os::battery_health();
                if h > 0.0 || w > 0.0 {
                    health = Some((h, w));
                }
            }
            if !gate.is_active() { continue; }
            if pdh.is_none() { pdh = PdhCounters::open(); }
            if !nvml_tried {
                nvml = Nvml::open();
                nvml_tried = true;
            }
            if !gate.is_active() { continue; }
            let mut s = sample_real(&dchu, &mut smoother, &mut pdh, nvml.as_ref(),
                health.unwrap_or((0.0, 0.0)));
            tick += 1;
            if tick % 5 == 1 {
                s.brightness = os::screen_brightness();
            } else {
                s.brightness = shared.lock().unwrap().brightness;
            }
            let degraded = s.err.is_some() || (s.cpu_temp.is_none() && s.cpu_mhz.is_none());
            fail_streak = if degraded { (fail_streak + 1).min(3) } else { 0 };
            let sleep_sec = match fail_streak { 0 => 1, 1..=2 => 2, _ => 4 };
            *shared.lock().unwrap() = s;
            std::thread::sleep(Duration::from_secs(sleep_sec));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{sane_ec_temp, SamplingGate};

    #[test]
    fn ec_temp_rejects_sensor_error_byte() {
        assert_eq!(sane_ec_temp(0), Some(0.0));
        assert_eq!(sane_ec_temp(94), Some(94.0));
        assert_eq!(sane_ec_temp(125), Some(125.0));
        assert_eq!(sane_ec_temp(126), None);
        assert_eq!(sane_ec_temp(255), None);
    }

    #[test]
    fn empty_and_stress_snapshots_are_finite() {
        let e = super::TelemetrySnapshot::empty();
        assert!(e.cpu_temp.is_none() && e.cpu_watts.is_none());
        assert!(e.battery_minutes.is_none());
        let s = super::TelemetrySnapshot::stress();
        assert_eq!(s.cpu_temp, Some(100.0));
        assert_eq!(s.cpu_fan_rpm, Some(9999.0));
        assert_eq!(s.battery_percent, Some(100.0));
        assert_eq!(s.runtime_t, vec![40, 28, 60, 45, 85, 60, 100, 100]);
    }

    #[test]
    fn sampling_gate_requires_a_visible_page() {
        let g = SamplingGate::new(false, false);
        assert!(!g.is_active());
        g.set_mini(true);
        assert!(g.is_active());
        g.set_main(true);
        g.set_mini(false);
        assert!(g.is_active());
        g.set_main(false);
        assert!(!g.is_active());
    }
}

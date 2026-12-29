//! 不可变遥测快照 + 1 秒后台采样线程，主窗口与托盘小窗共享同一份 Arc<Mutex<TelemetrySnapshot>>。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::dchu::Dchu;
use super::smoother::Smoother;

#[derive(Debug, Clone)]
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
    pub charger_enabled: bool, pub charger_start: i32, pub charger_stop: i32,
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
            power_mode: 2, fan_mode: 6, gpu_mode: 2, charger_enabled: true,
            charger_start: 70, charger_stop: 80, runtime_t: vec![], runtime_raw: vec![],
            curve_health: None, err: None,
        }
    }

    /// --mock-stress 极值样本：100°C / 9999 RPM / 100% / 120.5W / 电量 100%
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
            charger_enabled: true, charger_start: 70, charger_stop: 80,
            runtime_t: vec![40, 28, 60, 45, 85, 60, 100, 100],
            runtime_raw: vec![71, 115, 165, 255],
            curve_health: Some("ok".into()), err: None,
        }
    }
}

pub type SharedSnapshot = Arc<Mutex<TelemetrySnapshot>>;

pub fn start_sampler(
    dchu: Arc<Dchu>,
    shared: SharedSnapshot,
    stop: Arc<Mutex<bool>>,
    mock_stress: bool,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        if mock_stress {
            *shared.lock().unwrap() = TelemetrySnapshot::stress();
            return;
        }
        let mut smoother = Smoother::new();
        loop {
            if *stop.lock().unwrap() { break; }
            let b13 = dchu.get_buffer(13, 256);
            let app2 = dchu.read_app_settings(2, 0, 256);
            let mut s = TelemetrySnapshot::empty();
            if b13.len() >= 24 {
                s.runtime_t = b13[16..24].to_vec();
                s.runtime_raw = b13[17..24].to_vec();
                s.fan_mode = 6;
            }
            if app2.len() > 0x23 {
                s.power_mode = app2[0] as i32;
                s.gpu_mode = app2[0x20] as i32;
            }
            s.cpu_temp = Some(smoother.smooth("cpuT", 0.0, 1.0));
            s.cpu_watts = Some(smoother.smooth("cpuW", 0.0, 1.0));
            s.cpu_fan_rpm = Some(smoother.smooth("cpuR", b13.get(17).copied().unwrap_or(0) as f64 / 255.0 * 100.0, 30.0));
            *shared.lock().unwrap() = s;
            std::thread::sleep(Duration::from_secs(1));
        }
    })
}


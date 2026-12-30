//! EMA + 死区阈值：温度 ≥1°C、功耗 ≥1W、RPM ≥30 才更新显示，抑制数值跳动。

use std::collections::HashMap;

pub struct Smoother {
    ema: HashMap<&'static str, f64>,
}

impl Smoother {
    pub fn new() -> Self { Self { ema: HashMap::new() } }

    pub fn smooth(&mut self, key: &'static str, raw: f64, deadzone: f64) -> f64 {
        if !raw.is_finite() || raw.abs() > 1e6 {
            return self.ema.get(key).copied().unwrap_or(0.0);
        }
        match self.ema.get(key).copied() {
            None => { self.ema.insert(key, raw); raw }
            Some(prev) => {
                let next = prev + 0.35 * (raw - prev);
                if (next - prev).abs() < deadzone { prev }
                else { self.ema.insert(key, next); next }
            }
        }
    }

    /// 可选采样值：过滤 NaN/Inf/极端异常值，失败时保留上一次有效 EMA 而非污染状态
    pub fn smooth_opt(&mut self, key: &'static str, raw: Option<f64>, deadzone: f64) -> Option<f64> {
        match raw {
            Some(v) if v.is_finite() && v.abs() <= 1e6 => Some(self.smooth(key, v, deadzone)),
            _ => self.ema.get(key).copied(),
        }
    }
}

impl Default for Smoother { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::Smoother;

    #[test]
    fn first_sample_passes_through() {
        let mut s = Smoother::new();
        assert_eq!(s.smooth("cpuT", 55.0, 1.0), 55.0);
    }

    #[test]
    fn deadzone_suppresses_small_jitter() {
        let mut s = Smoother::new();
        s.smooth("cpuT", 60.0, 1.0);
        assert_eq!(s.smooth("cpuT", 60.4, 1.0), 60.0);
        assert!(s.smooth("cpuT", 80.0, 1.0) > 60.0);
    }

    #[test]
    fn nan_and_inf_do_not_poison_ema() {
        let mut s = Smoother::new();
        s.smooth("cpuT", 70.0, 1.0);
        assert_eq!(s.smooth("cpuT", f64::NAN, 1.0), 70.0);
        assert_eq!(s.smooth("cpuT", f64::INFINITY, 1.0), 70.0);
        assert_eq!(s.smooth_opt("cpuT", Some(f64::NEG_INFINITY), 1.0), Some(70.0));
        assert_eq!(s.smooth_opt("cpuT", None, 1.0), Some(70.0));
        assert_eq!(s.smooth_opt("cpuT", Some(90.0), 1.0), Some(77.0));
    }

    #[test]
    fn absurd_sample_is_rejected() {
        let mut s = Smoother::new();
        assert_eq!(s.smooth_opt("cpuW", Some(1e9), 1.0), None);
        assert_eq!(s.smooth_opt("cpuW", Some(120.5), 1.0), Some(120.5));
        assert_eq!(s.smooth_opt("cpuW", Some(1e9), 1.0), Some(120.5));
    }
}


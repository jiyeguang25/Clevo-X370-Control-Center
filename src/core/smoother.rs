//! EMA + 死区阈值：温度 ≥1°C、功耗 ≥1W、RPM ≥30 才更新显示，抑制数值跳动。

use std::collections::HashMap;

pub struct Smoother {
    ema: HashMap<String, f64>,
}

impl Smoother {
    pub fn new() -> Self { Self { ema: HashMap::new() } }

    pub fn smooth(&mut self, key: &str, raw: f64, deadzone: f64) -> f64 {
        if !raw.is_finite() || raw.abs() > 1e6 {
            return self.ema.get(key).copied().unwrap_or(0.0);
        }
        match self.ema.get(key).copied() {
            None => { self.ema.insert(key.into(), raw); raw }
            Some(prev) => {
                let next = prev + 0.35 * (raw - prev);
                if (next - prev).abs() < deadzone { prev }
                else { self.ema.insert(key.into(), next); next }
            }
        }
    }

    /// 可选采样值：过滤 NaN/Inf/极端异常值，失败时保留上一次有效 EMA 而非污染状态
    pub fn smooth_opt(&mut self, key: &str, raw: Option<f64>, deadzone: f64) -> Option<f64> {
        match raw {
            Some(v) if v.is_finite() && v.abs() <= 1e6 => Some(self.smooth(key, v, deadzone)),
            _ => self.ema.get(key).copied(),
        }
    }
}

impl Default for Smoother { fn default() -> Self { Self::new() } }


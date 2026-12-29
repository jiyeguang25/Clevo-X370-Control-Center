//! EMA + 死区阈值：温度 ≥1°C、功耗 ≥1W、RPM ≥30 才更新显示，抑制数值跳动。

use std::collections::HashMap;

pub struct Smoother {
    ema: HashMap<String, f64>,
}

impl Smoother {
    pub fn new() -> Self { Self { ema: HashMap::new() } }

    pub fn smooth(&mut self, key: &str, raw: f64, deadzone: f64) -> f64 {
        match self.ema.get(key).copied() {
            None => { self.ema.insert(key.into(), raw); raw }
            Some(prev) => {
                let next = prev + 0.35 * (raw - prev);
                if (next - prev).abs() < deadzone { prev }
                else { self.ema.insert(key.into(), next); next }
            }
        }
    }
}

impl Default for Smoother { fn default() -> Self { Self::new() } }


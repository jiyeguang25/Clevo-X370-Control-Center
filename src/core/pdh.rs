//! Windows PDH 性能计数器（常驻 query，微秒级采样；v6.1 同款计数器路径）。

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;

#[repr(C)]
struct PdhCounterValue {
    format: u32,
    value: f64,
    _pad: [u8; 16],
}

#[link(name = "pdh")]
unsafe extern "system" {
    fn PdhOpenQueryW(data_source: *const u16, user_data: usize, query: *mut *mut c_void) -> i32;
    fn PdhAddEnglishCounterW(query: *mut c_void, counter_path: *const u16, user_data: usize, counter: *mut *mut c_void) -> i32;
    fn PdhCollectQueryData(query: *mut c_void) -> i32;
    fn PdhGetFormattedCounterValue(counter: *mut c_void, format: u32, reserved: *mut u32, value: *mut PdhCounterValue) -> i32;
    fn PdhCloseQuery(query: *mut c_void) -> i32;
}

const PDH_FMT_DOUBLE: u32 = 0x00000200;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

unsafe fn double_of(c: *mut c_void) -> Option<f64> {
    let mut v = std::mem::zeroed::<PdhCounterValue>();
    let mut ty = 0u32;
    if c.is_null() { return None; }
    let rc = PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE, &mut ty, &mut v);
    if rc != 0 || v.format != 0 || !v.value.is_finite() { return None; }
    Some(v.value)
}

pub struct PdhCounters {
    query: *mut c_void,
    perf: *mut c_void,
    util: *mut c_void,
    rapl: *mut c_void,
    warmed: bool,
    fail_streak: u32,
}

impl PdhCounters {
    pub fn open() -> Option<Self> {
        unsafe {
            let mut q = std::ptr::null_mut();
            if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 { return None; }
            let mut perf = std::ptr::null_mut();
            let mut util = std::ptr::null_mut();
            let mut rapl = std::ptr::null_mut();
            if PdhAddEnglishCounterW(q, wide(r"\Processor Information(_Total)\% Processor Performance").as_ptr(), 0, &mut perf) != 0 {
                PdhCloseQuery(q); return None;
            }
            let _ = PdhAddEnglishCounterW(q, wide(r"\Processor Information(_Total)\% Processor Utility").as_ptr(), 0, &mut util);
            let _ = PdhAddEnglishCounterW(q, wide(r"\Energy Meter(rapl_package0_pkg)\Power").as_ptr(), 0, &mut rapl);
            let _ = PdhCollectQueryData(q);
            Some(Self { query: q, perf, util, rapl, warmed: false, fail_streak: 0 })
        }
    }

    /// 返回 (CPU 等效 MHz, 利用率 %, 封装功耗 W)
    pub fn sample(&mut self, base_mhz: f64) -> (Option<f64>, Option<f64>, Option<f64>) {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                self.fail_streak += 1;
                if self.fail_streak >= 5 {
                    if let Some(fresh) = Self::open() { *self = fresh; } // 自动关闭旧 query
                }
                return (None, None, None);
            }
            self.fail_streak = 0;
            if !self.warmed { self.warmed = true; return (None, None, None); }
            let perf = double_of(self.perf).filter(|&v| v > 0.0 && v <= 1000.0);
            let util = if self.util.is_null() { None } else { double_of(self.util).filter(|&v| (0.0..=100.0).contains(&v)) };
            let rapl = if self.rapl.is_null() { None } else { double_of(self.rapl).filter(|&v| (0.0..=100000.0).contains(&v)) };
            let mhz = perf.map(|p| base_mhz * p / 100.0);
            let watts = rapl.map(|w| w / 1000.0);
            (mhz, util, watts)
        }
    }
}

impl Drop for PdhCounters {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query); }
    }
}

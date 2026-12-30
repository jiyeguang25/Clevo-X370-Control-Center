//! 进程内动态加载 nvml.dll 读取 GPU 时钟/功耗/利用率；不可用时回退 nvidia-smi。
use std::os::windows::process::CommandExt;

use libloading::Library;

pub struct GpuSample { pub mhz: Option<f64>, pub watts: Option<f64>, pub util: Option<f64> }

type NvmlInit = unsafe extern "C" fn() -> i32;
type NvmlShutdown = unsafe extern "C" fn() -> i32;
type NvmlGetHandle = unsafe extern "C" fn(u32, *mut *mut std::ffi::c_void) -> i32;
type NvmlClock = unsafe extern "C" fn(*mut std::ffi::c_void, i32, *mut u32) -> i32;
type NvmlPower = unsafe extern "C" fn(*mut std::ffi::c_void, *mut u32) -> i32;
type NvmlUtil = unsafe extern "C" fn(*mut std::ffi::c_void, *mut NvmlUtilRates) -> i32;

#[repr(C)]
struct NvmlUtilRates { gpu: u32, memory: u32 }

pub struct Nvml {
    _lib: &'static Library,
    shutdown: unsafe extern "C" fn() -> i32,
    handle: *mut std::ffi::c_void,
    clock: unsafe extern "C" fn(*mut std::ffi::c_void, i32, *mut u32) -> i32,
    power: unsafe extern "C" fn(*mut std::ffi::c_void, *mut u32) -> i32,
    util: unsafe extern "C" fn(*mut std::ffi::c_void, *mut NvmlUtilRates) -> i32,
}

impl Nvml {
    pub fn open() -> Option<Self> {
        let lib = unsafe { Library::new(r"C:\Windows\System32\nvml.dll").ok()? };
        unsafe {
            let init: libloading::Symbol<NvmlInit> = lib.get(b"nvmlInit_v2\0").ok()?;
            let shutdown: libloading::Symbol<NvmlShutdown> = lib.get(b"nvmlShutdown\0").ok()?;
            let get_handle: libloading::Symbol<NvmlGetHandle> = lib.get(b"nvmlDeviceGetHandleByIndex_v2\0")
                .or_else(|_| lib.get(b"nvmlDeviceGetHandleByIndex\0")).ok()?;
            let clock: libloading::Symbol<NvmlClock> = lib.get(b"nvmlDeviceGetClockInfo\0").ok()?;
            let power: libloading::Symbol<NvmlPower> = lib.get(b"nvmlDeviceGetPowerUsage\0").ok()?;
            let util: libloading::Symbol<NvmlUtil> = lib.get(b"nvmlDeviceGetUtilizationRates\0").ok()?;
            let shutdown_fn = *shutdown;
            let (clock_fn, power_fn, util_fn) = (*clock, *power, *util);
            if init() != 0 { return None; }
            let mut h = std::ptr::null_mut();
            if get_handle(0, &mut h) != 0 {
                let _ = shutdown_fn();
                return None;
            }
            let lib: &'static Library = Box::leak(Box::new(lib));
            Some(Self { _lib: lib, shutdown: shutdown_fn, handle: h,
                clock: clock_fn, power: power_fn, util: util_fn })
        }
    }

    pub fn sample(&self) -> GpuSample {
        unsafe {
            let mut mhz = 0u32; let mut mw = 0u32; let mut u = NvmlUtilRates { gpu: 0, memory: 0 };
            let _ = (self.clock)(self.handle, 0, &mut mhz);
            let _ = (self.power)(self.handle, &mut mw);
            let _ = (self.util)(self.handle, &mut u);
            sane_gpu_sample(
                if mhz > 0 { Some(mhz as f64) } else { None },
                if mw > 0 { Some(mw as f64 / 1000.0) } else { None },
                Some(u.gpu as f64),
            )
        }
    }
}

fn sane_gpu_sample(mhz: Option<f64>, watts: Option<f64>, util: Option<f64>) -> GpuSample {
    GpuSample {
        mhz: mhz.filter(|&v| v.is_finite() && (0.0..=10000.0).contains(&v)),
        watts: watts.filter(|&v| v.is_finite() && (0.0..=1000.0).contains(&v)),
        util: util.filter(|&v| v.is_finite() && (0.0..=100.0).contains(&v)),
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe { (self.shutdown)(); }
    }
}

pub fn sample_gpu(nvml: Option<&Nvml>) -> GpuSample {
    if let Some(n) = nvml { return n.sample(); }
    let out = std::process::Command::new(r"C:\Windows\System32\nvidia-smi.exe")
        .args(["--query-gpu=clocks.sm,power.draw,utilization.gpu", "--format=csv,noheader,nounits"])
        .creation_flags(crate::core::process::CREATE_NO_WINDOW)
        .output().ok();
    if let Some(out) = out {
        let s = String::from_utf8_lossy(&out.stdout);
        let parts: Vec<&str> = s.lines().next().unwrap_or("").split(',').map(|p| p.trim()).collect();
        if parts.len() >= 3 {
            return sane_gpu_sample(
                parts[0].parse().ok(),
                parts[1].parse().ok(),
                parts[2].parse().ok(),
            );
        }
    }
    GpuSample { mhz: None, watts: None, util: None }
}

#[cfg(test)]
mod tests {
    use super::sane_gpu_sample;

    #[test]
    fn gpu_sample_filters_out_of_range_values() {
        let s = sane_gpu_sample(Some(1800.0), Some(120.5), Some(72.0));
        assert_eq!(s.mhz, Some(1800.0));
        assert_eq!(s.watts, Some(120.5));
        assert_eq!(s.util, Some(72.0));
        let bad = sane_gpu_sample(Some(f64::NAN), Some(9999.0), Some(150.0));
        assert_eq!(bad.mhz, None);
        assert_eq!(bad.watts, None);
        assert_eq!(bad.util, None);
    }
}





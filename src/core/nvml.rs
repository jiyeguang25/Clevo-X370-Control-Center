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
        let lib: &'static Library = Box::leak(Box::new(unsafe { Library::new(r"C:\Windows\System32\nvml.dll").ok()? }));
        unsafe {
            let init: libloading::Symbol<NvmlInit> = lib.get(b"nvmlInit_v2\0").ok()?;
            let shutdown: libloading::Symbol<NvmlShutdown> = lib.get(b"nvmlShutdown\0").ok()?;
            let get_handle: libloading::Symbol<NvmlGetHandle> = lib.get(b"nvmlDeviceGetHandleByIndex_v2\0")
                .or_else(|_| lib.get(b"nvmlDeviceGetHandleByIndex\0")).ok()?;
            let clock: libloading::Symbol<NvmlClock> = lib.get(b"nvmlDeviceGetClockInfo\0").ok()?;
            let power: libloading::Symbol<NvmlPower> = lib.get(b"nvmlDeviceGetPowerUsage\0").ok()?;
            let util: libloading::Symbol<NvmlUtil> = lib.get(b"nvmlDeviceGetUtilizationRates\0").ok()?;
            if init() != 0 { return None; }
            let mut h = std::ptr::null_mut();
            if get_handle(0, &mut h) != 0 { return None; }
            Some(Self { _lib: lib, shutdown: *shutdown, handle: h, clock: *clock, power: *power, util: *util })
        }
    }

    pub fn sample(&self) -> GpuSample {
        unsafe {
            let mut mhz = 0u32; let mut mw = 0u32; let mut u = NvmlUtilRates { gpu: 0, memory: 0 };
            let _ = (self.clock)(self.handle, 0, &mut mhz);
            let _ = (self.power)(self.handle, &mut mw);
            let _ = (self.util)(self.handle, &mut u);
            GpuSample {
                mhz: if mhz > 0 { Some(mhz as f64) } else { None },
                watts: if mw > 0 { Some(mw as f64 / 1000.0) } else { None },
                util: Some(u.gpu as f64),
            }
        }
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
            return GpuSample {
                mhz: parts[0].parse().ok(),
                watts: parts[1].parse().ok(),
                util: parts[2].parse().ok(),
            };
        }
    }
    GpuSample { mhz: None, watts: None, util: None }
}





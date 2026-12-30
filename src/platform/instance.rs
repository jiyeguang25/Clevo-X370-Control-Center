//! 单实例互斥：Local\ClevoHelper.Panel.Rust

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(lpMutexAttributes: *const c_void, bInitialOwner: i32, lpName: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
    fn ReleaseMutex(hMutex: *mut c_void) -> i32;
    fn CloseHandle(hObject: *mut c_void) -> i32;
}

pub struct SingleInstance {
    _handle: *mut c_void,
}

impl SingleInstance {
    pub fn acquire(name: &str) -> Option<Self> {
        let wide: Vec<u16> = std::ffi::OsStr::new(name).encode_wide().chain(std::iter::once(0)).collect();
        let h = unsafe { CreateMutexW(std::ptr::null(), 1, wide.as_ptr()) };
        if h.is_null() { return None; }
        let err = unsafe { GetLastError() };
        if err == 183 {
            unsafe { CloseHandle(h); } // 仅关闭本进程的重复句柄，不动持有者
            return None; // ERROR_ALREADY_EXISTS
        }
        Some(Self { _handle: h })
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self._handle);
            CloseHandle(self._handle);
        }
    }
}


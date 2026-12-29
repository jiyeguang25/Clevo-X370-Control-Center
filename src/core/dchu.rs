//! InsydeDCHU.dll → AcpiBridge.sys (ACPI\CLV0001) → ACPI _DSM
//! UUID 93f224e4-fbdc-4bbf-add6-db71bdc0afad。所有写入口统一经 ModelGuard。

use libloading::{Library, Symbol};
use std::path::Path;

use super::guard::ModelGuard;

type FnGetInt = unsafe extern "system" fn(i32, *mut i32) -> i32;
type FnGetBuf = unsafe extern "system" fn(i32, *mut u8) -> i32;
type FnSet = unsafe extern "system" fn(i32, *const u8, i32) -> i32;
type FnSetEx = unsafe extern "system" fn(i32, *const u8, i32, *mut u8) -> i32;
type FnReadApp = unsafe extern "system" fn(i32, i32, i32, *mut u8) -> i32;
type FnWriteApp = unsafe extern "system" fn(i32, i32, i32, *const u8) -> i32;

pub struct Dchu {
    _lib: &'static Library,
    get_int: Symbol<'static, FnGetInt>,
    get_buf: Symbol<'static, FnGetBuf>,
    set_data: Symbol<'static, FnSet>,
    set_ex: Symbol<'static, FnSetEx>,
    read_app: Symbol<'static, FnReadApp>,
    write_app: Symbol<'static, FnWriteApp>,
    pub guard: ModelGuard,
}

impl Dchu {
    pub fn load(path: &Path, guard: ModelGuard) -> Result<Self, String> {
        // SAFETY: 按实测导出名绑定，libloading 持有 Library 生命周期
        let lib = unsafe { Library::new(path) }.map_err(|e| format!("无法加载 {}: {}", path.display(), e))?;
        let lib: &'static Library = Box::leak(Box::new(lib));
        unsafe {
            let get_int = lib.get(b"GetDCHU_Data_Integer\0").map_err(|e| e.to_string())?;
            let get_buf = lib.get(b"GetDCHU_Data_Buffer\0").map_err(|e| e.to_string())?;
            let set_data = lib.get(b"SetDCHU_Data\0").map_err(|e| e.to_string())?;
            let set_ex = lib.get(b"SetDCHU_DataEx\0").map_err(|e| e.to_string())?;
            let read_app = lib.get(b"ReadAppSettings\0").map_err(|e| e.to_string())?;
            let write_app = lib.get(b"WriteAppSettings\0").map_err(|e| e.to_string())?;
            Ok(Self { _lib: lib, get_int, get_buf, set_data, set_ex, read_app, write_app, guard })
        }
    }

    // ---- 只读（不拦截机型） ----
    pub fn get_integer(&self, cmd: i32) -> i32 {
        let mut v = 0i32;
        unsafe { (self.get_int)(cmd, &mut v); }
        v
    }
    pub fn get_buffer(&self, cmd: i32, len: usize) -> Vec<u8> {
        let mut buf = vec![0u8; len + 64];
        unsafe { (self.get_buf)(cmd, buf.as_mut_ptr()); }
        buf[..len].to_vec()
    }
    pub fn read_app_settings(&self, page: i32, offset: i32, len: usize) -> Vec<u8> {
        let mut buf = vec![0u8; len + 64];
        unsafe { (self.read_app)(page, offset, len as i32, buf.as_mut_ptr()); }
        buf[..len].to_vec()
    }

    // ---- 写入（统一守卫） ----
    pub fn set_data(&self, cmd: i32, frame: &[u8]) -> Result<i32, String> {
        self.guard.ensure_write()?;
        Ok(unsafe { (self.set_data)(cmd, frame.as_ptr(), frame.len() as i32) })
    }
    pub fn set_data_ex(&self, cmd: i32, frame: &[u8], output: &mut [u8]) -> Result<i32, String> {
        self.guard.ensure_write()?;
        Ok(unsafe { (self.set_ex)(cmd, frame.as_ptr(), frame.len() as i32, output.as_mut_ptr()) })
    }
    pub fn write_app_settings(&self, page: i32, offset: i32, data: &[u8]) -> Result<i32, String> {
        self.guard.ensure_write()?;
        Ok(unsafe { (self.write_app)(page, offset, data.len() as i32, data.as_ptr()) })
    }
}

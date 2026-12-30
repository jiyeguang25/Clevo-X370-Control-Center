//! InsydeDCHU.dll → AcpiBridge.sys (ACPI\CLV0001) → ACPI _DSM
//! UUID 93f224e4-fbdc-4bbf-add6-db71bdc0afad。所有写入口统一经 ModelGuard。

use libloading::{Library, Symbol};
use std::path::Path;

use super::guard::ModelGuard;


type FnGetBuf = unsafe extern "system" fn(i32, *mut u8) -> i32;
type FnSet = unsafe extern "system" fn(i32, *const u8, i32) -> i32;
type FnSetEx = unsafe extern "system" fn(i32, *const u8, i32, *mut u8) -> i32;
type FnReadApp = unsafe extern "system" fn(i32, i32, i32, *mut u8) -> i32;
type FnWriteApp = unsafe extern "system" fn(i32, i32, i32, *const u8) -> i32;

pub struct Dchu {
    _lib: &'static Library,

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
        unsafe {
            let get_buf: Symbol<FnGetBuf> = lib.get(b"GetDCHU_Data_Buffer\0").map_err(|e| e.to_string())?;
            let set_data: Symbol<FnSet> = lib.get(b"SetDCHU_Data\0").map_err(|e| e.to_string())?;
            let set_ex: Symbol<FnSetEx> = lib.get(b"SetDCHU_DataEx\0").map_err(|e| e.to_string())?;
            let read_app: Symbol<FnReadApp> = lib.get(b"ReadAppSettings\0").map_err(|e| e.to_string())?;
            let write_app: Symbol<FnWriteApp> = lib.get(b"WriteAppSettings\0").map_err(|e| e.to_string())?;
            let (get_buf, set_data, set_ex, read_app, write_app) = (
                std::mem::transmute::<Symbol<FnGetBuf>, Symbol<'static, FnGetBuf>>(get_buf),
                std::mem::transmute::<Symbol<FnSet>, Symbol<'static, FnSet>>(set_data),
                std::mem::transmute::<Symbol<FnSetEx>, Symbol<'static, FnSetEx>>(set_ex),
                std::mem::transmute::<Symbol<FnReadApp>, Symbol<'static, FnReadApp>>(read_app),
                std::mem::transmute::<Symbol<FnWriteApp>, Symbol<'static, FnWriteApp>>(write_app),
            );
            let lib: &'static Library = Box::leak(Box::new(lib));
            Ok(Self { _lib: lib, get_buf, set_data, set_ex, read_app, write_app, guard })
        }
    }

    // ---- 只读（不拦截机型） ----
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
        let len = frame_len_i32(frame.len())?;
        Ok(unsafe { (self.set_data)(cmd, frame.as_ptr(), len) })
    }
    pub fn set_data_ex(&self, cmd: i32, frame: &[u8], output: &mut [u8]) -> Result<i32, String> {
        self.guard.ensure_write()?;
        let len = frame_len_i32(frame.len())?;
        Ok(unsafe { (self.set_ex)(cmd, frame.as_ptr(), len, output.as_mut_ptr()) })
    }
    pub fn write_app_settings(&self, page: i32, offset: i32, data: &[u8]) -> Result<i32, String> {
        self.guard.ensure_write()?;
        let len = frame_len_i32(data.len())?;
        Ok(unsafe { (self.write_app)(page, offset, len, data.as_ptr()) })
    }
}

fn frame_len_i32(len: usize) -> Result<i32, String> {
    if len > i32::MAX as usize {
        Err(format!("帧长度 {} 超出 i32 上限", len))
    } else {
        Ok(len as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::frame_len_i32;

    #[test]
    fn frame_length_conversion_is_safe() {
        assert_eq!(frame_len_i32(0), Ok(0));
        assert_eq!(frame_len_i32(256), Ok(256));
        assert!(frame_len_i32(usize::MAX).is_err());
    }
}


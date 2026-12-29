//! 子进程统一隐藏（CREATE_NO_WINDOW）与 CLI 控制台输出（GUI 子系统下直写 CONOUT$）。

use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;

pub const CREATE_NO_WINDOW: u32 = 0x08000000;
const GENERIC_READ: u32 = 0x80000000;
const GENERIC_WRITE: u32 = 0x40000000;
const OPEN_EXISTING: u32 = 3;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn AttachConsole(process_id: u32) -> i32;
    fn GetStdHandle(n_std_handle: u32) -> *mut c_void;
    fn CreateFileW(name: *const u16, desired: u32, share: u32, sec: *mut c_void,
        disp: u32, flags: u32, tmpl: *mut c_void) -> *mut c_void;
    fn WriteFile(h: *mut c_void, buf: *const u8, len: u32, written: *mut u32, overlapped: *mut c_void) -> i32;
}

pub fn hidden(cmd: &mut Command) -> &mut Command {
    cmd.creation_flags(CREATE_NO_WINDOW)
}

static CONOUT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static CLI_FILE: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// CLI 模式挂回父控制台并缓存 CONOUT$ 句柄；GUI 模式不调用，绝不产生控制台。
/// 验收脚本可设 CLEVOHELPER_CLI_OUT 指定输出文件（GUI 子系统下 PowerShell 重定向不传递句柄）。
pub fn attach_cli() {
    unsafe {
        let mut h = GetStdHandle(0xFFFFFFF5u32);
        if h.is_null() || h as isize == -1 {
            let _ = AttachConsole(0xFFFFFFFF); // ATTACH_PARENT_PROCESS
            let wide: Vec<u16> = "CONOUT$".encode_utf16().chain(std::iter::once(0)).collect();
            h = CreateFileW(wide.as_ptr(), GENERIC_READ | GENERIC_WRITE, 3,
                std::ptr::null_mut(), OPEN_EXISTING, 0, std::ptr::null_mut());
        }
        CONOUT.store(h as usize, std::sync::atomic::Ordering::Release);
    }
    if let Ok(p) = std::env::var("CLEVOHELPER_CLI_OUT") {
        let path = std::path::PathBuf::from(p);
        let _ = std::fs::write(&path, "");
        *CLI_FILE.lock().unwrap() = Some(path);
    }
}

pub fn write_out(s: &str) {
    let h = CONOUT.load(std::sync::atomic::Ordering::Acquire) as *mut c_void;
    if !h.is_null() && h as isize != -1 {
        unsafe {
            let mut written = 0u32;
            WriteFile(h, s.as_bytes().as_ptr(), s.len() as u32, &mut written, std::ptr::null_mut());
        }
    }
    if let Some(p) = CLI_FILE.lock().unwrap().as_ref() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(p) {
            let _ = f.write_all(s.as_bytes());
        }
    }
}

#[macro_export]
macro_rules! cli_println {
    ($($t:tt)*) => {
        $crate::core::process::write_out(&format!("{}\n", format_args!($($t)*)))
    };
}


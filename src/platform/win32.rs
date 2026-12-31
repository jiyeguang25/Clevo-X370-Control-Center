//! Win32 窗口辅助：分层透明度、置顶、仅全屏隐藏判定。

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> *mut std::ffi::c_void;
    fn GetWindowLongPtrW(hWnd: *mut std::ffi::c_void, nIndex: i32) -> isize;
    fn SetWindowLongPtrW(hWnd: *mut std::ffi::c_void, nIndex: i32, dwNewLong: isize) -> isize;
    fn SetLayeredWindowAttributes(hWnd: *mut std::ffi::c_void, crKey: u32, bAlpha: u8, dwFlags: u32) -> i32;
    fn SetWindowPos(
        hWnd: *mut std::ffi::c_void, hWndInsertAfter: *mut std::ffi::c_void,
        x: i32, y: i32, cx: i32, cy: i32, uFlags: u32,
    ) -> i32;
    fn GetForegroundWindow() -> *mut std::ffi::c_void;
    fn GetWindowRect(hWnd: *mut std::ffi::c_void, lpRect: *mut RECT) -> i32;
    fn GetClassNameW(hWnd: *mut std::ffi::c_void, lpClassName: *mut u16, nMaxCount: i32) -> i32;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn PostMessageW(hWnd: *mut std::ffi::c_void, Msg: u32, wParam: usize, lParam: isize) -> i32;
}

#[repr(C)]
struct RECT { left: i32, top: i32, right: i32, bottom: i32 }

const GWL_EXSTYLE: i32 = -20;
const WS_EX_LAYERED: isize = 0x00080000;
const LWA_ALPHA: u32 = 0x00000002;
const HWND_TOPMOST: *mut std::ffi::c_void = -1isize as *mut std::ffi::c_void;
const HWND_NOTOPMOST: *mut std::ffi::c_void = -2isize as *mut std::ffi::c_void;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOACTIVATE: u32 = 0x0010;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const WM_PAINT: u32 = 0x000F;

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn find_by_title(title: &str) -> Option<*mut std::ffi::c_void> {
    let w = to_wide(title);
    let h = unsafe { FindWindowW(std::ptr::null(), w.as_ptr()) };
    if h.is_null() { None } else { Some(h) }
}

/// 唤醒隐藏的 eframe 主窗口：Windows 不会给不可见窗口投递普通重绘（RDW_INTERNALPAINT
/// 对隐藏窗口无效），这里直接投递一条 WM_PAINT，让 winit 派发 RedrawRequested，
/// 驱动一帧 `update()`。托盘事件线程用它把「显示主面板 / 小窗 / 电源模式 / 退出」
/// 等动作送进主循环。
pub fn wake_main_window() {
    if let Some(hwnd) = find_by_title("ClevoHelper") {
        unsafe {
            let _ = PostMessageW(hwnd, WM_PAINT, 0, 0);
        }
    }
}

pub fn apply_window_style(title: &str, opacity_pct: i32, topmost: bool) {
    let Some(hwnd) = find_by_title(title) else { return };
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if ex & WS_EX_LAYERED == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED);
        }
        let alpha = ((opacity_pct.clamp(20, 100) as u32 * 255) / 100) as u8;
        SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
        SetWindowPos(
            hwnd,
            if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST },
            0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// 前景窗口覆盖整个主屏幕时视为全屏（游戏/沉浸式应用），可用于「仅全屏显示」。
pub fn foreground_is_fullscreen() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() { return false; }
        // 排除桌面/任务栏/资源管理器等常驻全屏窗口，避免误判
        let mut cls = [0u16; 128];
        let n = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
        let name = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
        if matches!(name.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "CabinetWClass" | "ConsoleWindowClass") {
            return false;
        }
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(hwnd, &mut r) == 0 { return false; }
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        (r.right - r.left) >= w - 2 && (r.bottom - r.top) >= h - 2 && r.left <= 2 && r.top <= 2
    }
}

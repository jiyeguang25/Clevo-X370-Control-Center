//! WH_KEYBOARD_LL 全局热键（默认关闭；退出卸载；无 OSD，反馈走状态胶囊/托盘小窗）。

use crossbeam_channel::{unbounded, Receiver, Sender};
use std::ffi::c_void;

use super::tray::TrayAction;

#[repr(C)]
struct KbdLlHookStruct {
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
struct Msg {
    hwnd: *mut c_void,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt_x: i32,
    pt_y: i32,
}

type HookProc = extern "system" fn(i32, usize, isize) -> isize;

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowsHookExW(id_hook: i32, lpfn: HookProc, hmod: *mut c_void, dw_thread_id: u32) -> *mut c_void;
    fn UnhookWindowsHookEx(hhk: *mut c_void) -> i32;
    fn CallNextHookEx(hhk: *mut c_void, n_code: i32, w_param: usize, l_param: isize) -> isize;
    fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
    fn GetMessageW(lp_msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
    fn PeekMessageW(lp_msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32, remove: u32) -> i32;
    fn PostThreadMessageW(id_thread: u32, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn GetAsyncKeyState(v_key: i32) -> i16;
    fn GetCurrentThreadId() -> u32;
}

static TX: std::sync::atomic::AtomicPtr<c_void> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

extern "system" fn hook_proc(n_code: i32, w_param: usize, l_param: isize) -> isize {
    unsafe {
        if n_code >= 0 && w_param == 0x0100 {
            let data = &*(l_param as *const KbdLlHookStruct);
            let ctrl = (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0;
            let alt = (GetAsyncKeyState(0x12) as u16 & 0x8000) != 0;
            if ctrl && alt {
                let ptr = TX.load(std::sync::atomic::Ordering::Acquire) as *const Sender<TrayAction>;
                if !ptr.is_null() {
                    let action = match data.vk_code as u8 {
                        b'1' => Some(TrayAction::Power(1)), // 省电
                        b'2' => Some(TrayAction::Power(0)), // 安静
                        b'3' => Some(TrayAction::Power(3)), // 均衡
                        b'4' => Some(TrayAction::Power(2)), // 性能
                        b'5' => Some(TrayAction::FanCycle),  // 风扇自动 ↔ 最大
                        _ => None,
                    };
                    if let Some(a) = action { let _ = (*ptr).send(a); }
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param)
    }
}

pub struct GlobalHotkeys {
    thread_id: u32,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl GlobalHotkeys {
    pub fn install() -> Result<(Self, Receiver<TrayAction>), String> {
        let (tx, rx) = unbounded();
        let ready = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let ready_c = ready.clone();
        let tx_c = tx.clone();
        let handle = std::thread::spawn(move || {
            unsafe {
                PeekMessageW(std::ptr::null_mut(), std::ptr::null_mut(), 0, 0, 0x0001); // WM_QUIT peek
                let tid = GetCurrentThreadId();
                ready_c.store(tid, std::sync::atomic::Ordering::Release);
                let h = SetWindowsHookExW(13, hook_proc, GetModuleHandleW(std::ptr::null()), 0);
                if !h.is_null() {
                    TX.store(Box::into_raw(Box::new(tx_c)) as *mut c_void, std::sync::atomic::Ordering::Release);
                    let mut msg = std::mem::zeroed::<Msg>();
                    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
                    UnhookWindowsHookEx(h);
                    let ptr = TX.swap(std::ptr::null_mut(), std::sync::atomic::Ordering::AcqRel);
                    if !ptr.is_null() { drop(Box::from_raw(ptr as *mut Sender<TrayAction>)); }
                }
            }
        });
        // 等待安装线程就绪
        let mut tid = 0;
        for _ in 0..50 {
            tid = ready.load(std::sync::atomic::Ordering::Acquire);
            if tid != 0 { break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if tid == 0 { return Err("热键线程启动失败".into()); }
        Ok((Self { thread_id: tid, handle: Some(handle) }, rx))
    }

}

impl Drop for GlobalHotkeys {
    fn drop(&mut self) {
        unsafe { PostThreadMessageW(self.thread_id, 0x0012, 0, 0); } // WM_QUIT
        if let Some(h) = self.handle.take() { let _ = h.join(); }
    }
}



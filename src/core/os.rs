//! 操作系统通道（Win32 原生 + 少量 WMI 辅助）：电池/RAM/亮度/触控板/NumLock/诊断包。
use std::os::windows::process::CommandExt;

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;

#[repr(C)]
struct SystemPowerStatus {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    reserved1: u8,
    battery_life_time: u32,
    battery_full_life_time: u32,
    battery_charge_rate: i32,
    battery_discharge_rate: u32,
    _pad: [u8; 16],
}

#[repr(C)]
struct MemoryStatusEx {
    length: u32,
    memory_load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page_file: u64,
    avail_page_file: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended: u64,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemPowerStatus(lpSystemPowerStatus: *mut SystemPowerStatus) -> i32;
    fn GlobalMemoryStatusEx(lpBuffer: *mut MemoryStatusEx) -> i32;
    fn GetKeyState(nVirtKey: i32) -> i16;
    fn keybd_event(bVk: u8, bScan: u8, dwFlags: u32, dwExtraInfo: usize);
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: *mut c_void,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> *mut c_void;
}

pub fn battery_state() -> (Option<f64>, bool) {
    unsafe {
        let mut s = std::mem::zeroed::<SystemPowerStatus>();
        if GetSystemPowerStatus(&mut s) == 0 { return (None, true); }
        let pct = if s.battery_life_percent == 255 { None } else { Some(s.battery_life_percent as f64) };
        let on_ac = s.ac_line_status == 1;
        (pct, on_ac)
    }
}

/// 主屏逻辑尺寸（用于小窗默认位置与越界钳制）。
/// 注意：GetSystemMetrics 返回物理像素，而 egui 的窗口位置使用逻辑像素，必须按系统 DPI 换算。
pub fn primary_screen_size() -> [f32; 2] {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetSystemMetrics(nIndex: i32) -> i32;
        fn GetDpiForSystem() -> u32;
    }
    unsafe {
        let w = GetSystemMetrics(0).max(320) as f32;
        let h = GetSystemMetrics(1).max(240) as f32;
        let dpi = GetDpiForSystem();
        let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
        [w / scale, h / scale]
    }
}

/// 写入 Unicode 剪贴板（CF_UNICODETEXT），用于「一键复制配置」
pub fn set_clipboard_text(text: &str) -> Result<(), String> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hWnd: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(uFormat: u32, hMem: *mut c_void) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> *mut c_void;
        fn GlobalLock(hMem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(hMem: *mut c_void) -> i32;
        fn GlobalFree(hMem: *mut c_void) -> *mut c_void;
    }
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 { return Err("打开剪贴板失败".into()); }
        if EmptyClipboard() == 0 { CloseClipboard(); return Err("清空剪贴板失败".into()); }
        let h = GlobalAlloc(0x0002, wide.len() * 2);
        if h.is_null() { CloseClipboard(); return Err("分配剪贴板内存失败".into()); }
        let p = GlobalLock(h) as *mut u16;
        if p.is_null() {
            GlobalFree(h);
            CloseClipboard();
            return Err("锁定剪贴板内存失败".into());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
        GlobalUnlock(h);
        let ok = !SetClipboardData(13, h).is_null();
        if !ok { GlobalFree(h); } // 成功时系统接管 h，失败时自行释放
        CloseClipboard();
        if ok { Ok(()) } else { Err("写入剪贴板失败".into()) }
    }
}

/// 现有 Startup 快捷方式是否存在（与 v1.5 autostart.ps1 同一位置）
pub fn autostart_enabled() -> bool {
    std::env::var_os("APPDATA")
        .map(|p| std::path::PathBuf::from(p)
            .join(r"Microsoft\Windows\Start Menu\Programs\Startup\ClevoHelper.lnk").exists())
        .unwrap_or(false)
}

/// 启用/关闭开机自启：与 v1.5 一致使用 Startup 目录 .lnk（不使用会被 Defender 隔离的 .vbs）
pub fn autostart_arguments(show_window: bool) -> &'static str {
    if show_window { "" } else { "--tray" }
}

pub fn set_autostart(enabled: bool, show_window: bool) -> Result<(), String> {
    let ps_quote = |s: String| s.replace('\'', "''");
    let cmd = if enabled {
        let exe = std::env::var_os("LOCALAPPDATA")
            .map(|p| std::path::PathBuf::from(p).join(r"ClevoHelper\ClevoHelper.exe"))
            .filter(|p| p.exists())
            .or_else(|| std::env::current_exe().ok())
            .ok_or_else(|| "无法确定开机自启目标 exe".to_string())?;
        let dir = exe.parent().unwrap_or(std::path::Path::new("."));
        let args = autostart_arguments(show_window);
        format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Startup')) 'ClevoHelper.lnk')); $s.TargetPath='{}'; $s.Arguments='{}'; $s.WorkingDirectory='{}'; $s.Save();",
            ps_quote(exe.to_string_lossy().into_owned()),
            args,
            ps_quote(dir.to_string_lossy().into_owned()),
        )
    } else {
        "$p=Join-Path ([Environment]::GetFolderPath('Startup')) 'ClevoHelper.lnk'; if(Test-Path -LiteralPath $p){ Remove-Item -LiteralPath $p -Force };".into()
    };
    let out = crate::core::process::spawn_locked(|| {
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &cmd])
            .creation_flags(crate::core::process::CREATE_NO_WINDOW)
            .output()
    }).map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err("写入 Startup 快捷方式失败".into()) }
}

/// Windows 估算的剩余续航分钟数（0xFFFFFFFF 表示未知，接电源时返回 None）
pub fn battery_minutes_remaining() -> Option<u32> {
    unsafe {
        let mut s = std::mem::zeroed::<SystemPowerStatus>();
        if GetSystemPowerStatus(&mut s) == 0 || s.ac_line_status == 1 { return None; }
        if s.battery_life_time == u32::MAX || s.battery_life_time == 0 { return None; }
        Some(s.battery_life_time / 60)
    }
}

pub fn ram_mb() -> (u32, u32) {
    unsafe {
        let mut m = std::mem::zeroed::<MemoryStatusEx>();
        m.length = std::mem::size_of::<MemoryStatusEx>() as u32;
        if GlobalMemoryStatusEx(&mut m) == 0 { return (0, 0); }
        ((m.total_phys / (1024 * 1024)) as u32, (m.avail_phys / (1024 * 1024)) as u32)
    }
}

pub fn numlock_on() -> bool {
    unsafe { (GetKeyState(0x90) as u16 & 1) != 0 }
}

#[repr(C)]
struct InputUnion { ki: [u8; 32] } // INPUT union 最大成员 MOUSEINPUT = 32 字节
#[repr(C)]
struct Input { ty: u32, u: InputUnion }

#[link(name = "user32")]
unsafe extern "system" {
    fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
}

/// 用 SendInput 发送 NumLock 切换；返回 (是否发送成功, 读回的当前状态)
pub fn toggle_numlock(on: bool) -> (bool, bool) {
    if numlock_on() == on { return (true, numlock_on()); }
    unsafe {
        let mut down = std::mem::zeroed::<Input>();
        down.ty = 1; down.u.ki[0] = 0x90; // VK_NUMLOCK
        let mut up = std::mem::zeroed::<Input>();
        up.ty = 1; up.u.ki[0] = 0x90; up.u.ki[4] = 2; // KEYEVENTF_KEYUP at offset 4
        let sent = SendInput(2, [down, up].as_ptr(), std::mem::size_of::<Input>() as i32);
        std::thread::sleep(std::time::Duration::from_millis(120));
        (sent == 2, numlock_on())
    }
}

/// 原厂触控板通知：Ctrl + Win + F24（v6.1 逐字节一致）
pub fn notify_touchpad() {
    unsafe {
        for (vk, flags) in [(0x11u8, 0u32), (0x5B, 0), (0x87, 0), (0x11, 2), (0x5B, 2), (0x87, 2)] {
            keybd_event(vk, 0, flags, 0);
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

const TOUCHPAD_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\PrecisionTouchPad\Status";

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(hKey: *mut c_void, lpSubKey: *const u16, ulOptions: u32, samDesired: u32, phkResult: *mut *mut c_void) -> i32;
    fn RegQueryValueExW(hKey: *mut c_void, lpValueName: *const u16, lpReserved: *mut u32,
        lpType: *mut u32, lpData: *mut u8, lpcbData: *mut u32) -> i32;
    fn RegSetValueExW(hKey: *mut c_void, lpValueName: *const u16, lpReserved: u32,
        dwType: u32, lpData: *const u8, cbData: u32) -> i32;
    fn RegCloseKey(hKey: *mut c_void) -> i32;
}

pub fn touchpad_enabled() -> Option<bool> {
    let key = to_wide(TOUCHPAD_KEY);
    let val = to_wide("Enabled");
    let mut h = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(-2147483647isize as *mut c_void, key.as_ptr(), 0, 0x0001, &mut h) != 0 { return None; }
        let mut ty = 0u32; let mut data = 0u32; let mut len = 4u32;
        let rc = RegQueryValueExW(h, val.as_ptr(), std::ptr::null_mut(), &mut ty,
            &mut data as *mut u32 as *mut u8, &mut len);
        RegCloseKey(h);
        if rc != 0 { None } else { Some(data != 0) }
    }
}

pub fn set_touchpad_enabled(on: bool) -> Result<bool, String> {
    let key = to_wide(TOUCHPAD_KEY);
    let val = to_wide("Enabled");
    let mut h = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(-2147483647isize as *mut c_void, key.as_ptr(), 0, 0x0002, &mut h) != 0 {
            return Err("PrecisionTouchPad 状态键不存在".into());
        }
        let d = on as u32;
        let rc = RegSetValueExW(h, val.as_ptr(), 0, 4, &d as *const u32 as *const u8, 4);
        RegCloseKey(h);
        if rc != 0 { return Err("写入 PrecisionTouchPad 注册表失败".into()); }
    }
    notify_touchpad();
    std::thread::sleep(std::time::Duration::from_millis(250));
    Ok(touchpad_enabled().unwrap_or(on))
}

// ---- 原生显示器亮度（dxva2.dll，零子进程 / 零弹窗）----
#[repr(C)]
#[derive(Clone, Copy)]
struct PhysicalMonitor {
    handle: *mut c_void,
    desc: [u16; 128],
}

#[link(name = "dxva2")]
unsafe extern "system" {
    fn GetNumberOfPhysicalMonitorsFromHMONITOR(h_monitor: *mut c_void, count: *mut u32) -> i32;
    fn GetPhysicalMonitorsFromHMONITOR(h_monitor: *mut c_void, count: u32, arr: *mut PhysicalMonitor) -> i32;
    fn DestroyPhysicalMonitors(count: u32, arr: *mut PhysicalMonitor) -> i32;
    fn GetMonitorBrightness(h: *mut c_void, min: *mut u32, cur: *mut u32, max: *mut u32) -> i32;
    fn SetMonitorBrightness(h: *mut c_void, brightness: u32) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Point { x: i32, y: i32 }

#[link(name = "user32")]
unsafe extern "system" {
    fn MonitorFromPoint(pt: Point, flags: u32) -> *mut c_void;
}

unsafe fn with_first_monitor<T>(f: impl FnOnce(*mut c_void) -> Option<T>) -> Option<T> {
    let hm = MonitorFromPoint(Point { x: 0, y: 0 }, 1); // MONITOR_DEFAULTTOPRIMARY
    if hm.is_null() { return None; }
    let mut count = 0u32;
    if GetNumberOfPhysicalMonitorsFromHMONITOR(hm, &mut count) == 0 || count == 0 { return None; }
    // 防御性上限：正常每个 HMONITOR 只有 1~2 个物理显示器；异常驱动返回离谱数量时放弃原生通道。
    if count > 64 { return None; }
    let mut arr = vec![PhysicalMonitor { handle: std::ptr::null_mut(), desc: [0; 128] }; count as usize];
    if GetPhysicalMonitorsFromHMONITOR(hm, count, arr.as_mut_ptr()) == 0 { return None; }
    let res = if arr[0].handle.is_null() { None } else { f(arr[0].handle) };
    DestroyPhysicalMonitors(count, arr.as_mut_ptr());
    res
}

/// 调用一次 powershell 执行 WMI 查询（仅电池健康等启动期低频通道，CREATE_NO_WINDOW 隐藏）。
fn ps_one(cmd: &str) -> Option<String> {
    let out = crate::core::process::spawn_locked(|| {
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", cmd])
            .creation_flags(crate::core::process::CREATE_NO_WINDOW)
            .output()
    }).ok()?;
    if !out.status.success() { return None; }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn screen_brightness() -> Option<i32> {
    let native = unsafe {
        with_first_monitor(|h| {
            let mut min = 0u32; let mut cur = 0u32; let mut max = 0u32;
            if GetMonitorBrightness(h, &mut min, &mut cur, &mut max) == 0 { return None; }
            if max <= min { return None; }
            Some(((cur - min) as f64 * 100.0 / (max - min) as f64).round() as i32)
        })
    };
    native.or_else(|| ps_one("(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction SilentlyContinue | Select-Object -First 1).CurrentBrightness").and_then(|s| s.parse().ok()))
}

pub fn set_screen_brightness(pct: i32) -> Result<i32, String> {
    let target = pct.clamp(0, 100);
    let res = unsafe {
        with_first_monitor(|h| {
            let mut min = 0u32; let mut cur = 0u32; let mut max = 0u32;
            if GetMonitorBrightness(h, &mut min, &mut cur, &mut max) == 0 { return None; }
            if max <= min { return None; }
            let raw = min + ((max - min) * target as u32 + 50) / 100;
            if SetMonitorBrightness(h, raw) == 0 { return None; }
            let mut got = 0u32;
            if GetMonitorBrightness(h, &mut min, &mut got, &mut max) == 0 { return None; }
            Some(((got - min) as f64 * 100.0 / (max - min) as f64).round() as i32)
        })
    };
    if let Some(got) = res {
        return if (got - target).abs() > 2 {
            Err(format!("亮度读回不一致：期望 {}%，实际 {}%", target, got))
        } else { Ok(got) };
    }
    // dxva2 不可用时回退 Windows WMI（CREATE_NO_WINDOW，无可见终端）
    let cmd = format!(
        "$m=Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction Stop | Select-Object -First 1; Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness -Arguments @{{Timeout=[uint32]1;Brightness=[byte]{}}} | Out-Null; (Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness | Select-Object -First 1).CurrentBrightness",
        target);
    let out = crate::core::process::spawn_locked(|| {
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &cmd])
            .creation_flags(crate::core::process::CREATE_NO_WINDOW)
            .output()
    }).map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("原生 dxva2 与 WMI 亮度控制均不可用".into());
    }
    let got = String::from_utf8_lossy(&out.stdout).trim().parse::<i32>().unwrap_or(target);
    if (got - target).abs() > 2 { Err(format!("亮度读回不一致：期望 {}%，实际 {}%", target, got)) }
    else { Ok(got) }
}

/// 电池健康（设计/满充容量，仅启动时调用一次）
pub fn battery_health() -> (f64, f64) {
    let s = ps_one(
        "$d=(Get-WmiObject -Namespace root/wmi -Class BatteryStaticData -ErrorAction SilentlyContinue | Select-Object -First 1).DesignedCapacity; $f=(Get-WmiObject -Namespace root/wmi -Class BatteryFullChargedCapacity -ErrorAction SilentlyContinue | Select-Object -First 1).FullChargedCapacity; '{0}|{1}' -f $d,$f"
    ).unwrap_or_default();
    let mut it = s.split('|');
    let d = it.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let f = it.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let health = if d > 0.0 { (f / d * 100.0).round() } else { 0.0 };
    (health, f / 1000.0)
}

/// Windows 电池报告输出路径（与旧版 PowerShell 面板一致）
pub fn battery_report_path() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("ClevoHelper")
        .join("artifacts")
        .join("battery-report.html")
}

fn shell_open(path: &std::path::Path) -> Result<(), String> {
    let file: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let op = to_wide("open");
    let r = unsafe {
        ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1)
    };
    if r as isize > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecuteW 打开失败（code={}）", r as isize))
    }
}

/// 打开上次生成的电池报告；尚未生成时返回明确错误
pub fn open_battery_report() -> Result<(), String> {
    let path = battery_report_path();
    if !path.is_file() {
        return Err("还没有生成过电池报告，请先点击“生成电池报告”".into());
    }
    shell_open(&path)
}

/// 调用 powercfg /batteryreport 生成 HTML 报告，并用系统默认程序打开
pub fn generate_battery_report_file() -> Result<(std::path::PathBuf, u64), String> {
    let path = battery_report_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建 artifacts 目录失败：{e}"))?;
    }
    let path_s = path.to_string_lossy().into_owned();
    let out = crate::core::process::spawn_locked(|| {
        std::process::Command::new("powercfg.exe")
            .args(["/batteryreport", "/output", path_s.as_str()])
            .creation_flags(crate::core::process::CREATE_NO_WINDOW)
            .output()
    }).map_err(|e| format!("启动 powercfg 失败：{e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("powercfg 生成电池报告失败：{}", err.trim()));
    }
    if !path.is_file() {
        return Err("powercfg 已结束但未找到 battery-report.html".into());
    }
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok((path, size))
}

pub fn generate_battery_report() -> Result<String, String> {
    let (path, size) = generate_battery_report_file()?;
    match shell_open(&path) {
        Ok(()) => Ok(format!("电池报告已生成并打开：{}（{} 字节）", path.display(), size)),
        Err(e) => Ok(format!("电池报告已生成：{}（{} 字节，自动打开失败：{}）", path.display(), size, e)),
    }
}

/// Windows 电源计划（节能/平衡/高性能）
pub fn set_power_plan(plan: i32) -> Result<(), String> {
    // 用明确 GUID，避免 SCHEME_MIN/SCHEME_MAX 别名在不同系统上语义混淆：
    // 0=节能(a1841308) 1=平衡(381b4222) 2=高性能(8c5e7fda)
    let guid = match plan {
        0 => "a1841308-3541-4fab-bc81-f71556f20b4a",
        1 => "381b4222-f694-41f0-9685-ff5bb260df2e",
        _ => "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c",
    };
    let out = crate::core::process::spawn_locked(|| {
        std::process::Command::new("powercfg.exe")
            .args(["/S", guid]).creation_flags(crate::core::process::CREATE_NO_WINDOW).output()
    }).map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err("powercfg 切换电源计划失败".into()) }
}

/// 脱敏文本：序列号（含守卫读不到时的兜底模式）、邮箱、用户目录与用户名
pub fn redact_text(info: &str, serial: &str) -> String {
    let needs_scan = !serial.is_empty()
        || info.contains('@')
        || info.contains(r"C:\Users\")
        || info.contains("NKX370SN")
        || info.contains("X370SN");
    if !needs_scan { return info.to_string(); }
    let mut s = if serial.is_empty() { info.to_string() } else { info.replace(serial, "[REDACTED-SN]") };
    // 兜底：即使守卫读不到序列号，也按 X370SN 序列格式遮蔽
    let bytes = s.as_bytes().to_vec();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        let rest = &s[i..];
        if rest.starts_with("NKX370SN") || rest.starts_with("X370SN") {
            let prefix = if rest.starts_with("NKX370SN") { 8 } else { 6 };
            let mut end = i + prefix;
            while end < bytes.len() && bytes[end].is_ascii_alphanumeric() { end += 1; }
            out.push_str("[REDACTED-SN]");
            i = end;
            continue;
        }
        if rest.starts_with("C:\\Users\\") {
            out.push_str("C:\\Users\\[REDACTED-USER]");
            i += 9;
            while i < bytes.len() && bytes[i] != b'\\' && bytes[i] != b' ' && bytes[i] != b'"' { i += 1; }
            continue;
        }
        let ch = rest.chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    s = out;
    // 邮箱兜底
    let mut masked = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut j = 0;
    while j < chars.len() {
        if chars[j] == '@' {
            let start = (0..j).rev().find(|&k| !chars[k].is_ascii_alphanumeric() && chars[k] != '.' && chars[k] != '_')
                .map(|k| k + 1).unwrap_or(0);
            let mut end = j + 1;
            while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '.') { end += 1; }
            masked.truncate(start); // 回退已追加的邮箱本地部分，避免重复前缀
            masked.push_str("[REDACTED-MAIL]");
            j = end;
        } else {
            masked.push(chars[j]);
            j += 1;
        }
    }
    masked
}

/// 脱敏诊断包（覆盖序列号/邮箱/用户名/路径）
pub fn export_diag_pack(serial: &str, info: &str) -> Result<String, String> {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(|p| std::path::PathBuf::from(p).join("ClevoHelper/artifacts"))
        .unwrap_or_else(|| std::path::PathBuf::from("artifacts"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("diagnostics.json");
    let json = diag_json(serial, info);
    let text = serde_json::to_string_pretty(&json).unwrap_or_default();
    std::fs::write(&path, &text).map_err(|e| e.to_string())?;
    // 同时留一份时间戳副本，避免历史诊断被下一次导出覆盖
    let stamped = dir.join(format!("diagnostics-{}.json", diag_stamp()));
    let _ = std::fs::write(&stamped, &text);
    Ok(path.to_string_lossy().to_string())
}

fn diag_json(serial: &str, info: &str) -> serde_json::Value {
    let redacted = redact_text(info, serial);
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "model": "COLORFUL X17 Pro Max (X370SN)",
        "serial": "[REDACTED-SN]",
        "info": redacted,
    })
}

fn diag_stamp() -> String {
    #[repr(C)]
    struct SystemTime { w_year: u16, w_month: u16, w_day_of_week: u16, w_day: u16,
        w_hour: u16, w_minute: u16, w_second: u16, w_milliseconds: u16 }
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetLocalTime(lpSystemTime: *mut SystemTime); }
    unsafe {
        let mut t = std::mem::zeroed::<SystemTime>();
        GetLocalTime(&mut t);
        format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.w_year, t.w_month, t.w_day,
            t.w_hour, t.w_minute, t.w_second)
    }
}

#[cfg(test)]
mod tests {
    use super::redact_text;

    #[test]
    fn diagnostic_json_never_leaks_serial_or_email() {
        let v = super::diag_json("NKX370SNVG0000003C00530",
            "SN=NKX370SNVG0000003C00530 contact yeguang225@outlook.com");
        assert_eq!(v["serial"], "[REDACTED-SN]");
        let text = v.to_string();
        assert!(!text.contains("NKX370SNVG0000003C00530"));
        assert!(!text.contains("outlook.com"));
        assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn diagnostic_stamp_has_safe_filename_format() {
        let s = super::diag_stamp();
        assert_eq!(s.len(), 15);
        assert!(s.chars().all(|c| c.is_ascii_digit() || c == '-'));
        assert_eq!(s.chars().filter(|&c| c == '-').count(), 1);
    }

    #[test]
    fn redacts_serial_even_when_guard_serial_is_empty() {
        let s = redact_text("SN=NKX370SN123456789", "");
        assert!(!s.contains("NKX370SN"));
        assert!(s.contains("[REDACTED-SN]"));
    }

    #[test]
    fn redacts_email_and_user_path() {
        let s = redact_text(r"contact yeguang225@outlook.com at C:\Users\yeguang\AppData\Local", "");
        assert!(!s.contains("outlook.com"));
        assert!(!s.contains(r"C:\Users\yeguang"));
        assert!(s.contains("[REDACTED-MAIL]"));
        assert!(s.contains("[REDACTED-USER]"));
    }

    #[test]
    fn benign_logs_pass_through_unchanged() {
        assert_eq!(redact_text("键盘灯模式：波动 · 亮度 2", ""), "键盘灯模式：波动 · 亮度 2");
        assert_eq!(redact_text("风扇：自动", ""), "风扇：自动");
    }

    #[test]
    fn email_redaction_does_not_duplicate_prefix() {
        let s = redact_text(r"C:\Users\yeguang\artifacts\diagnostics.json yeguang225@outlook.com", "");
        assert_eq!(s.matches("yeguang").count(), 0);
        assert_eq!(s.matches("[REDACTED-MAIL]").count(), 1);
        assert_eq!(s.matches("[REDACTED-USER]").count(), 1);
    }

    #[test]
    fn redacts_explicit_serial() {
        let s = redact_text("MY-SERIAL-42 present", "MY-SERIAL-42");
        assert_eq!(s, "[REDACTED-SN] present");
    }

    #[test]
    fn memory_status_struct_matches_win32_and_reads_physical_memory() {
        // MEMORYSTATUSEX 必须正好 64 字节；多写填充会让 GlobalMemoryStatusEx 直接失败。
        assert_eq!(std::mem::size_of::<super::MemoryStatusEx>(), 64);
        let (total, avail) = super::ram_mb();
        assert!(total >= 1024, "总内存读取失败：{total} MB");
        assert!(avail <= total, "可用内存 {avail} MB 大于总内存 {total} MB");
        let screen = super::primary_screen_size();
        assert!(screen[0] >= 320.0 && screen[1] >= 240.0);
    }

    #[test]
    #[ignore = "会真实修改屏幕亮度并还原"]
    fn real_screen_brightness_write_roundtrips() {
        let orig = super::screen_brightness().expect("应能读取当前亮度");
        let target = if orig >= 50 { orig - 5 } else { orig + 5 };
        let got = super::set_screen_brightness(target).expect("应能写入亮度并读回");
        assert!((got - target).abs() <= 2, "写入 {target}% 读回 {got}%");
        let back = super::set_screen_brightness(orig).expect("应能还原亮度");
        assert!((back - orig).abs() <= 2, "还原 {orig}% 读回 {back}%");
    }

    #[test]
    fn battery_report_path_points_to_artifacts_html() {
        let p = super::battery_report_path();
        assert_eq!(p.file_name().and_then(|s| s.to_str()), Some("battery-report.html"));
        assert!(p.to_string_lossy().replace('\\', "/").contains("ClevoHelper/artifacts/battery-report.html"));
    }

    #[test]
    fn autostart_defaults_to_tray_and_can_show_window() {
        assert_eq!(super::autostart_arguments(false), "--tray");
        assert_eq!(super::autostart_arguments(true), "");
    }

    #[test]
    #[ignore = "会切换真实 Windows 电源计划并最终恢复平衡"]
    fn real_power_plan_guids_map_correctly() {
        let active = || -> String {
            let out = std::process::Command::new("powercfg.exe").arg("/getactivescheme").output().expect("powercfg");
            String::from_utf8_lossy(&out.stdout).to_lowercase()
        };
        super::set_power_plan(0).expect("saver");
        assert!(active().contains("a1841308-3541-4fab-bc81-f71556f20b4a"), "节能映射错误: {}", active());
        super::set_power_plan(2).expect("high performance");
        assert!(active().contains("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"), "高性能映射错误: {}", active());
        super::set_power_plan(1).expect("balanced");
        assert!(active().contains("381b4222-f694-41f0-9685-ff5bb260df2e"), "平衡映射错误: {}", active());
    }

    #[test]
    #[ignore = "会改写真实 Startup 快捷方式并最终恢复为 --tray"]
    fn real_autostart_shortcut_switches_arguments() {
        if !super::autostart_enabled() { return; }
        let read_args = || -> String {
            let out = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-Command",
                    "$s=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Startup')) 'ClevoHelper.lnk')); [Console]::Out.Write($s.Arguments)"])
                .output().expect("read shortcut");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        super::set_autostart(true, true).expect("write show-window shortcut");
        assert_eq!(read_args(), "", "显示主窗模式应不带 --tray");
        super::set_autostart(true, false).expect("write tray shortcut");
        assert_eq!(read_args(), "--tray", "托盘模式应带 --tray");
    }

    #[test]
    #[ignore = "需要真机电池 WMI 数据"]
    fn real_battery_health_reads_nonzero() {
        let (health, full_wh) = super::battery_health();
        assert!(health > 0.0 && health <= 100.0, "健康度异常：{health}");
        assert!(full_wh > 0.0, "满充容量异常：{full_wh}");
    }

    #[test]
    #[ignore = "会真实调用 powercfg 生成 battery-report.html"]
    fn real_battery_report_generates_html() {
        let (path, size) = super::generate_battery_report_file().expect("应能生成电池报告");
        assert!(path.is_file());
        assert!(size > 1024, "报告文件过小：{size}");
    }
}

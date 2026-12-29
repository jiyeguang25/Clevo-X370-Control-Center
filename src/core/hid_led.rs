//! ITE 048D:8910 键盘灯 HID：SetupAPI 枚举 + 7 字节 feature report [0xCC, cmd, d0..d3, 0x00]。
//! 无软件读回；写后由上层提示肉眼核对（2 秒白亮测试闪烁自动还原）。

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;

use crate::core::guard::ModelGuard;

const VID: u16 = 0x048D;
const PID: u16 = 0x8910;
const DIGCF_PRESENT: u32 = 0x0002;
const DIGCF_DEVICEINTERFACE: u32 = 0x0010;
const GENERIC_READ: u32 = 0x80000000;
const GENERIC_WRITE: u32 = 0x40000000;
const FILE_SHARE_READ: u32 = 0x00000001;
const FILE_SHARE_WRITE: u32 = 0x00000002;
const OPEN_EXISTING: u32 = 3;

#[repr(C)]
#[allow(non_snake_case)]
struct GUID { Data1: u32, Data2: u16, Data3: u16, Data4: [u8; 8] }
// HID 设备接口类 GUID {4D1E55B2-F16F-11CF-88CB-001111000030}
const HID_GUID: GUID = GUID {
    Data1: 0x4D1E55B2, Data2: 0xF16F, Data3: 0x11CF,
    Data4: [0x88, 0xCB, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30],
};

#[repr(C)]
#[allow(non_snake_case)]
struct SP_DEVICE_INTERFACE_DATA { cbSize: u32, InterfaceClassGuid: GUID, Flags: u32, Reserved: usize }

#[repr(C)]
#[allow(non_snake_case)]
struct SP_DEVICE_INTERFACE_DETAIL_DATA_W { cbSize: u32, DevicePath: [u16; 1] }

#[repr(C)]
#[allow(non_snake_case)]
struct HIDD_ATTRIBUTES { Size: u32, VendorID: u16, ProductID: u16, VersionNumber: u16 }

#[link(name = "setupapi")]
unsafe extern "system" {
    fn SetupDiGetClassDevsW(ClassGuid: *const GUID, Enumerator: *const u16, hwndParent: *mut c_void, Flags: u32) -> *mut c_void;
    fn SetupDiEnumDeviceInterfaces(DeviceInfoSet: *mut c_void, DeviceInfoData: *mut c_void,
        InterfaceClassGuid: *const GUID, MemberIndex: u32, DeviceInterfaceData: *mut SP_DEVICE_INTERFACE_DATA) -> i32;
    fn SetupDiGetDeviceInterfaceDetailW(DeviceInfoSet: *mut c_void, DeviceInterfaceData: *const SP_DEVICE_INTERFACE_DATA,
        DeviceInterfaceDetailData: *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W, DeviceInterfaceDetailDataSize: u32,
        RequiredSize: *mut u32, DeviceInfoData: *mut c_void) -> i32;
    fn SetupDiDestroyDeviceInfoList(DeviceInfoSet: *mut c_void) -> i32;
}

#[link(name = "hid")]
unsafe extern "system" {
    fn HidD_GetAttributes(HidDeviceObject: *mut c_void, Attributes: *mut HIDD_ATTRIBUTES) -> i32;
    fn HidD_SetFeature(HidDeviceObject: *mut c_void, ReportBuffer: *const u8, ReportBufferLength: u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileW(lpFileName: *const u16, dwDesiredAccess: u32, dwShareMode: u32,
        lpSecurityAttributes: *mut c_void, dwCreationDisposition: u32, dwFlagsAndAttributes: u32,
        hTemplateFile: *mut c_void) -> *mut c_void;
    fn CloseHandle(hObject: *mut c_void) -> i32;
}

pub struct HidLed {
    guard: ModelGuard,
}

impl HidLed {
    pub fn new(guard: ModelGuard) -> Self { Self { guard } }

    fn find_device_path() -> Option<String> {
        unsafe {
            let set = SetupDiGetClassDevsW(&HID_GUID, null_mut(), null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
            if set.is_null() || set as isize == -1 { return None; }
            let mut found = None;
            for idx in 0..128 {
                let mut data = SP_DEVICE_INTERFACE_DATA {
                    cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                    InterfaceClassGuid: HID_GUID, Flags: 0, Reserved: 0,
                };
                if SetupDiEnumDeviceInterfaces(set, null_mut(), &HID_GUID, idx, &mut data) == 0 { break; }
                let mut need = 0u32;
                SetupDiGetDeviceInterfaceDetailW(set, &data, null_mut(), 0, &mut need, null_mut());
                if need == 0 { continue; }
                let mut buf = vec![0u8; need as usize];
                let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
                (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(set, &data, detail, need, null_mut(), null_mut()) == 0 { continue; }
                let path_start = std::mem::size_of::<u32>();
                let path_w: Vec<u16> = buf[path_start..].chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
                let path = String::from_utf16_lossy(&path_w);
                let wide: Vec<u16> = std::ffi::OsStr::new(&path).encode_wide().chain(std::iter::once(0)).collect();
                let handle = CreateFileW(wide.as_ptr(), GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE, null_mut(), OPEN_EXISTING, 0, null_mut());
                if handle.is_null() || handle as isize == -1 { continue; }
                let mut attr = HIDD_ATTRIBUTES { Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32, VendorID: 0, ProductID: 0, VersionNumber: 0 };
                let ok = HidD_GetAttributes(handle, &mut attr) != 0 && attr.VendorID == VID && attr.ProductID == PID;
                CloseHandle(handle);
                if ok { found = Some(path); break; }
            }
            SetupDiDestroyDeviceInfoList(set);
            found
        }
    }

    pub fn write_report(&self, report: &[u8; 7]) -> Result<(), String> {
        self.guard.ensure_write()?;
        if report[0] != 0xCC { return Err("非法 HID 报告头（需 0xCC）".into()); }
        let path = Self::find_device_path().ok_or_else(|| "未找到 048D:8910 键盘灯 HID 设备".to_string())?;
        let wide: Vec<u16> = std::ffi::OsStr::new(&path).encode_wide().chain(std::iter::once(0)).collect();
        unsafe {
            let h = CreateFileW(wide.as_ptr(), GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE, null_mut(), OPEN_EXISTING, 0, null_mut());
            if h.is_null() || h as isize == -1 { return Err("打开 HID 设备失败".into()); }
            let ok = HidD_SetFeature(h, report.as_ptr(), 7) != 0;
            CloseHandle(h);
            if ok { Ok(()) } else { Err("HidD_SetFeature 写入失败（灯无软件读回，请肉眼核对）".into()) }
        }
    }

    pub fn clear_color(&self) -> Result<(), String> {
        self.write_report(&[0xCC, 0x00, 0x0C, 0, 0, 0, 0])
    }

    pub fn test_blink_white(&self) -> Result<(), String> {
        self.clear_color()?;
        self.write_report(&[0xCC, 0x01, 255, 255, 255, 10, 0])
    }

    pub fn report_from_led_frame(frame: &[u8]) -> Result<[u8; 7], String> {
        if frame.len() != 7 { return Err("HID 帧长度必须为 7".into()); }
        let mut r = [0u8; 7];
        r.copy_from_slice(frame);
        Ok(r)
    }
}

#[allow(dead_code)]
fn _unused(_: std::ffi::OsString) {}

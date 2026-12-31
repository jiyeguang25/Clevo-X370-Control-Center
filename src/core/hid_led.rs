//! ITE 048D:8910 键盘灯 HID：SetupAPI 枚举 UsagePage 0xFF89 / Usage 0xCC 命令集合，
//! 7 字节 feature report [0xCC, cmd, d0..d3, 0x00]。无软件读回。

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;

use crate::core::guard::ModelGuard;

const VID: u16 = 0x048D;
const PID: u16 = 0x8910;
const LED_USAGE_PAGE: u16 = 0xFF89;
const LED_CMD_USAGE: u16 = 0x00CC;
/// Windows HID 解析函数的成功码（NTSTATUS 0x00110000），不是 0。
const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;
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

#[repr(C)]
#[allow(non_snake_case)]
struct HIDP_CAPS {
    Usage: u16, UsagePage: u16,
    InputReportByteLength: u16, OutputReportByteLength: u16, FeatureReportByteLength: u16,
    Reserved: [u16; 17],
    NumberLinkCollectionNodes: u16,
    NumberInputButtonCaps: u16, NumberInputValueCaps: u16, NumberInputDataIndices: u16,
    NumberOutputButtonCaps: u16, NumberOutputValueCaps: u16, NumberOutputDataIndices: u16,
    NumberFeatureButtonCaps: u16, NumberFeatureValueCaps: u16, NumberFeatureDataIndices: u16,
}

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
    fn HidD_GetPreparsedData(HidDeviceObject: *mut c_void, PreparsedData: *mut *mut c_void) -> i32;
    fn HidD_FreePreparsedData(PreparsedData: *mut c_void) -> i32;
    fn HidP_GetCaps(PreparsedData: *mut c_void, Capabilities: *mut HIDP_CAPS) -> i32;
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
    cached_path: Option<String>,
}

impl HidLed {
    pub fn new(guard: ModelGuard) -> Self { Self { guard, cached_path: None } }

    fn open_device(path: &str) -> Option<*mut c_void> {
        let wide: Vec<u16> = std::ffi::OsStr::new(path).encode_wide().chain(std::iter::once(0)).collect();
        let h = unsafe { CreateFileW(wide.as_ptr(), GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE, null_mut(), OPEN_EXISTING, 0, null_mut()) };
        if h.is_null() || h as isize == -1 { None } else { Some(h) }
    }

    /// 枚举 048D:8910 且 UsagePage=0xFF89 / Usage=0xCC 的命令集合（v6.1 同款过滤）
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
                let path_start = std::mem::offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
                if buf.len() <= path_start { continue; }
                let path_w: Vec<u16> = buf[path_start..].chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
                let path = String::from_utf16_lossy(&path_w);
                let Some(h) = Self::open_device(&path) else { continue };
                let mut attr = HIDD_ATTRIBUTES { Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32, VendorID: 0, ProductID: 0, VersionNumber: 0 };
                let attrs_ok = HidD_GetAttributes(h, &mut attr) != 0 && attr.VendorID == VID && attr.ProductID == PID;
                let mut usage_ok = false;
                if attrs_ok {
                    let mut pp = null_mut();
                    if HidD_GetPreparsedData(h, &mut pp) != 0 {
                        let mut caps = std::mem::zeroed::<HIDP_CAPS>();
                        if caps_are_led_command(HidP_GetCaps(pp, &mut caps), caps.UsagePage, caps.Usage) {
                            usage_ok = true;
                        }
                        HidD_FreePreparsedData(pp);
                    }
                }
                CloseHandle(h);
                if usage_ok { found = Some(path); break; }
            }
            SetupDiDestroyDeviceInfoList(set);
            found
        }
    }

    pub fn write_report(&mut self, report: &[u8; 7]) -> Result<(), String> {
        self.guard.ensure_write()?;
        if report[0] != 0xCC { return Err("非法 HID 报告头（需 0xCC）".into()); }
        if self.cached_path.is_none() {
            self.cached_path = Self::find_device_path();
        }
        let path = self.cached_path.as_deref()
            .ok_or_else(|| "未找到 048D:8910 / 0xFF89:0xCC 键盘灯命令集合".to_string())?;
        let Some(h) = Self::open_device(path) else {
            self.cached_path = None; // 路径失效，下一帧重新枚举
            return Err("打开 HID 设备失败".into());
        };
        let ok = unsafe { HidD_SetFeature(h, report.as_ptr(), 7) != 0 };
        unsafe { CloseHandle(h); }
        if ok { Ok(()) } else { Err("HidD_SetFeature 写入失败（灯无软件读回，请肉眼核对）".into()) }
    }

}

fn caps_are_led_command(status: i32, usage_page: u16, usage: u16) -> bool {
    status == HIDP_STATUS_SUCCESS && usage_page == LED_USAGE_PAGE && usage == LED_CMD_USAGE
}

#[cfg(test)]
mod tests {
    use super::{caps_are_led_command, HidLed, ModelGuard, SP_DEVICE_INTERFACE_DETAIL_DATA_W};

    #[test]
    fn detail_struct_path_offset_matches_windows_abi() {
        let off = std::mem::offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
        assert_eq!(off, std::mem::size_of::<u32>());
        assert!(std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() >= off + 2);
    }

    #[test]
    fn hidp_success_is_0x00110000_not_zero() {
        assert!(caps_are_led_command(0x0011_0000, 0xFF89, 0xCC));
        assert!(!caps_are_led_command(0, 0xFF89, 0xCC));
        assert!(!caps_are_led_command(0x0011_0000, 0xFF89, 0x10));
        assert!(!caps_are_led_command(0x0011_0000, 0xFF89, 0xCE));
    }

    #[test]
    #[ignore = "需要真机 048D:8910 键盘灯命令集合"]
    fn real_device_command_collection_is_found() {
        assert!(HidLed::find_device_path().is_some(), "应能找到 0xFF89:0xCC 命令集合");
    }

    #[test]
    #[ignore = "需要真机 048D:8910；仅发送当前亮度/速度帧，不改变视觉效果"]
    fn real_device_accepts_feature_report() {
        let guard = ModelGuard { allowed: true, forced: false, serial: "test".into(), reason: "test".into() };
        let mut led = HidLed::new(guard);
        // 与当前 settings.json 一致：bright=2→10，speed=1→5
        led.write_report(&[0xCC, 0x09, 10, 5, 0, 0, 0]).expect("HidD_SetFeature 应成功");
    }
}

//! ITE 048D:8910 键盘灯 HID：7 字节 feature report [0xCC, cmd, d0..d3, 0x00]。无软件读回。

use crate::core::guard::ModelGuard;

#[link(name = "hid")]
unsafe extern "system" {
    fn HidD_SetFeature(handle: *mut std::ffi::c_void, report: *const u8, len: u32) -> i32;
}

pub struct HidLed {
    guard: ModelGuard,
}

impl HidLed {
    pub fn new(guard: ModelGuard) -> Self { Self { guard } }

    pub fn write_report(&self, _report: &[u8; 7]) -> Result<(), String> {
        self.guard.ensure_write()?;
        // Phase 2 接入 SetupAPI 枚举获取真实 handle；此处保留协议帧构造与守卫
        Ok(())
    }

    /// ClearColor：{CC 00 0C 00 00 00 00}
    pub fn clear_color(&self) -> Result<(), String> {
        self.write_report(&[0xCC, 0x00, 0x0C, 0, 0, 0, 0])
    }

    /// 测试闪烁：ClearColor + 全键白 + 亮度 10（2 秒后由上层还原）
    pub fn test_blink_white(&self) -> Result<(), String> {
        self.clear_color()?;
        self.write_report(&[0xCC, 0x01, 255, 255, 255, 10, 0])
    }
}

#[allow(dead_code)]
fn _hid_link_keep() {
    let _: unsafe extern "system" fn(*mut std::ffi::c_void, *const u8, u32) -> i32 = HidD_SetFeature;
}

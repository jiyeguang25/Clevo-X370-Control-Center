//! 机型守卫：读取 SMBIOS Type 1 序列号，包含 X370SN 才允许写入。
//! WMI/SMBIOS 查询失败时默认放行并留痕（与原 model-guard.ps1 一致）。
//! 逃生门：--force-write 或 CLEVOHELPER_FORCE_WRITE=1。
use std::os::windows::process::CommandExt;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemFirmwareTable(
        firmware_table_provider_signature: u32,
        firmware_table_id: u32,
        buffer_size: u32,
        buffer: *mut u8,
    ) -> u32;
}

fn clean_serial(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

fn read_smbios_serial() -> Result<String, String> {
    unsafe {
        let sig = u32::from_le_bytes(*b"RSMB");
        let size = GetSystemFirmwareTable(sig, 0, 0, std::ptr::null_mut());
        if size == 0 {
            return Err("GetSystemFirmwareTable 返回 0".into());
        }
        let mut buf = vec![0u8; size as usize + 4096];
        let got = GetSystemFirmwareTable(sig, 0, buf.len() as u32, buf.as_mut_ptr());
        if got == 0 || got as usize > buf.len() {
            return Err("GetSystemFirmwareTable 读取失败".into());
        }
        let raw = &buf[..got as usize];
        if raw.len() < 8 {
            return Err("SMBIOS 数据过短".into());
        }
        let table = &raw[8..];
        let mut off = 0usize;
        while off + 4 <= table.len() {
            let ty = table[off];
            let len = table[off + 1] as usize;
            if ty == 0 || len < 4 || off + len > table.len() {
                break;
            }
            if ty == 1 {
                // Type 1 System Information：offset 0x07 为 Serial Number 字符串索引
                let idx = if len > 0x07 { table[off + 0x07] } else { 0 };
                let mut str_off = off + len;
                let mut cur = 1u8;
                while str_off < table.len() && table[str_off] != 0 {
                    let end = (str_off..table.len()).find(|&i| table[i] == 0).unwrap_or(table.len());
                    if cur == idx && idx > 0 {
                        return Ok(clean_serial(&String::from_utf8_lossy(&table[str_off..end])));
                    }
                    cur = cur.wrapping_add(1);
                    str_off = end + 1;
                }
                return Ok(String::new());
            }
            // 跳过结构体 + 紧跟的双 NUL 结尾字符串表
            let mut str_off = off + len;
            let mut strings = 0usize;
            while str_off + 1 < table.len() && !(table[str_off] == 0 && table[str_off + 1] == 0) {
                if table[str_off] == 0 { strings += 1; }
                str_off += 1;
            }
            off = str_off + 2;
            if strings > 64 { off = off.min(table.len()); }
        }
        Err("SMBIOS Type 1 未找到".into())
    }
}

/// SMBIOS 不可用时回退到 WMI（仅一次，约 300ms），拿到真实序列号而不是绕过守卫。
fn read_wmi_serial() -> Result<String, String> {
    let out = crate::core::process::spawn_locked(|| {
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", "(Get-CimInstance Win32_ComputerSystemProduct).IdentifyingNumber"])
            .creation_flags(crate::core::process::CREATE_NO_WINDOW)
            .output()
    })
    .map_err(|e| e.to_string())?;
    if !out.status.success() { return Err("WMI 查询失败".into()); }
    Ok(clean_serial(&String::from_utf8_lossy(&out.stdout)))
}

#[derive(Debug, Clone)]
pub struct ModelGuard {
    pub allowed: bool,
    pub forced: bool,
    pub serial: String,
    pub reason: String,
}

impl ModelGuard {
    pub fn new(args: &[String]) -> Self {
        let forced = args.iter().any(|a| a.eq_ignore_ascii_case("--force-write"))
            || std::env::var("CLEVOHELPER_FORCE_WRITE").as_deref() == Ok("1");
        let (mut allowed, serial, mut reason) = match read_smbios_serial().or_else(|_| read_wmi_serial()) {
            Ok(s) if !s.is_empty() => {
                let ok = s.contains("X370SN");
                let r = format!("序列号={}", s);
                (ok, s, r)
            }
            Ok(_) => (true, String::new(), "序列号为空，跳过机型守卫".into()),
            Err(e) => (true, String::new(), format!("SMBIOS/WMI 查询失败，跳过机型守卫：{}", e)),
        };
        if forced {
            allowed = true;
            reason = "用户强制放行（--force-write / CLEVOHELPER_FORCE_WRITE=1）".into();
        }
        Self { allowed, forced, serial, reason }
    }

    pub fn ensure_write(&self) -> Result<(), String> {
        if self.allowed { Ok(()) } else { Err(format!("机型守卫拒绝写入：{}（只读监控仍可用）", self.reason)) }
    }
}

#[cfg(test)]
mod tests {
    use super::ModelGuard;

    fn guard(allowed: bool, forced: bool) -> ModelGuard {
        ModelGuard { allowed, forced, serial: "NKX370SN0001".into(), reason: "test".into() }
    }

    #[test]
    fn non_clevo_serial_blocks_write() {
        let g = guard(false, false);
        let err = g.ensure_write().unwrap_err();
        assert!(err.contains("机型守卫拒绝写入"));
        assert!(err.contains("只读监控仍可用"));
    }

    #[test]
    fn serial_cleaning_strips_control_chars() {
        assert_eq!(super::clean_serial("  NKX370SN1234\r\n\0 "), "NKX370SN1234");
        assert_eq!(super::clean_serial("\0\r\n  "), "");
    }

    #[test]
    fn allowed_or_forced_permits_write() {
        assert!(guard(true, false).ensure_write().is_ok());
        assert!(guard(true, true).ensure_write().is_ok());
    }
}





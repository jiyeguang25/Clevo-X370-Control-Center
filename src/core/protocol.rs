//! 蓝天 X370SN 真实协议（逐字节对照 PowerShell v6.1 / ControlCenter30）：
//!  - GetDCHU_Data_Buffer 12 = 风扇/温度遥测，13 = 运行时曲线，14 = 曲线写入
//!  - SetDCHU_Data(121, [value,0,0,sub], 4) = WMI 模式写入
//!  - SetDCHU_DataEx(4, frame[256], out[256]) = 显卡/FlexiCharger/键盘设置
//!  - AppSettings page 1/2/4 = 原厂持久化镜像与读回通道

use crate::core::dchu::Dchu;

pub const WMI_CMD: i32 = 121;
pub const SUB_FAN_MODE: u8 = 1;
pub const SUB_FAN_OFFSET: u8 = 14;
pub const SUB_POWER_MODE: u8 = 25;
pub const SUB_LOAD_FAN_DEFAULTS: u8 = 34;
pub const SUB_ANTI_DUST: u8 = 41;

pub const CMD4_GPU_READ: u8 = 0x15;
pub const CMD4_GPU_WRITE: u8 = 0x16;
pub const CMD4_KB_SET: u8 = 0x19;
pub const CMD4_FLEXI_READ: u8 = 0x1E;
pub const CMD4_FLEXI_WRITE: u8 = 0x1F;

pub fn cmd4(dchu: &Dchu, sub: u8, params: &[u8]) -> Result<Vec<u8>, String> {
    let mut frame = [0u8; 256];
    frame[0] = sub;
    for (i, &b) in params.iter().enumerate().take(255) { frame[i + 1] = b; }
    let mut out = [0u8; 320];
    dchu.set_data_ex(4, &frame, &mut out)?;
    Ok(out[..256].to_vec())
}

pub fn fan_raw_to_rpm(raw: u16) -> i32 {
    if raw == 0 { return 0; }
    (60.0 / (raw as f64 * 5.565217391304348E-05) * 2.0).round() as i32
}

pub fn duty_pct_to_raw(pct: i32) -> u8 {
    (pct.clamp(0, 100) as f64 * 255.0 / 100.0).round() as u8
}

pub fn duty_raw_to_pct(raw: u8) -> i32 {
    (raw as f64 * 100.0 / 255.0).round() as i32
}

/// 原厂公式 R = round(((Dhi - Dlo) / (Thi - Tlo)) * 2.55 * 16)
pub fn fan_slope(t_lo: i32, d_lo: i32, t_hi: i32, d_hi: i32) -> i32 {
    if t_hi <= t_lo { return 0; }
    (((d_hi - d_lo) as f64 / (t_hi - t_lo) as f64) * 2.55 * 16.0).round() as i32
}

/// 构造真实 256 字节 block-14 曲线帧（CPU/GPU1/GPU2 同表，斜率高字节在前）。
/// T1/D1=40/28%、T4/D4=100/100% 由 EC 固定，仅 T2/D2、T3/D3 可调。
pub fn build_curve_frame(t2: i32, d2: i32, t3: i32, d3: i32) -> Vec<u8> {
    let mut f = vec![0u8; 256];
    let d1 = duty_pct_to_raw(28);
    let d2r = duty_pct_to_raw(d2);
    let d3r = duty_pct_to_raw(d3);
    let d4 = duty_pct_to_raw(100);
    let nodes = [(40, d1, t2, d2r, t3, d3r, 100, d4)];
    for fan in 0..3 {
        if fan >= nodes.len() { break; }
        let (t1, _raw1, _t2, _raw2, _t3, _raw3, _t4, _raw4) = nodes[fan];
        let o = 0x02 + fan * 4;
        f[o] = t2 as u8; f[o + 1] = d2r;
        f[o + 2] = t3 as u8; f[o + 3] = d3r;
        let slopes = [
            fan_slope(t1, 28, t2, d2),
            fan_slope(t2, d2, t3, d3),
            fan_slope(t3, d3, 100, 100),
        ];
        let so = 0x0E + fan * 6;
        for (i, s) in slopes.iter().enumerate() {
            f[so + i * 2] = ((*s >> 8) & 0xFF) as u8;
            f[so + i * 2 + 1] = (*s & 0xFF) as u8;
        }
    }
    f
}

/// WMI 121 模式写入 + AppSettings 镜像 + 读回校验（v6.1 的 Write-WmiMode）。
pub fn write_wmi_mode(dchu: &Dchu, sub: u8, value: i32, page: i32, offset: i32) -> Result<bool, String> {
    let payload = [value as u8, 0, 0, sub];
    dchu.set_data(WMI_CMD, &payload)?;
    let mirror = [value as u8];
    dchu.write_app_settings(page, offset, &mirror)?;
    let back = dchu.read_app_settings(page, offset, 1);
    Ok(back.first().copied() == Some(value as u8))
}

#[derive(Debug, Clone, Default)]
pub struct FlexiCharger {
    pub enabled: bool,
    pub start: i32,
    pub stop: i32,
    pub start_options: Vec<i32>,
    pub stop_options: Vec<i32>,
}

pub fn get_flexi_charger(dchu: &Dchu) -> FlexiCharger {
    let out = cmd4(dchu, CMD4_FLEXI_READ, &[]).unwrap_or_default();
    let mut fc = FlexiCharger {
        enabled: out.first().copied().unwrap_or(0) != 0,
        start: out.get(1).copied().unwrap_or(0) as i32,
        stop: out.get(2).copied().unwrap_or(0) as i32,
        ..Default::default()
    };
    for i in 16..=31 { if let Some(&v) = out.get(i) { if v != 0 { fc.start_options.push(v as i32); } } }
    for i in 32..=47 { if let Some(&v) = out.get(i) { if v != 0 { fc.stop_options.push(v as i32); } } }
    fc
}

pub fn set_flexi_charger(dchu: &Dchu, enabled: bool, start: i32, stop: i32) -> Result<FlexiCharger, String> {
    let before = get_flexi_charger(dchu);
    let (s, e) = if enabled { (start, stop) } else { (before.start, before.stop) };
    if enabled {
        if !before.start_options.is_empty() && !before.start_options.contains(&s) {
            return Err(format!("EC 不接受起始电量 {}%（可选 {:?}）", s, before.start_options));
        }
        if !before.stop_options.is_empty() && !before.stop_options.contains(&e) {
            return Err(format!("EC 不接受停止电量 {}%（可选 {:?}）", e, before.stop_options));
        }
        if s >= e { return Err(format!("起始电量必须小于停止电量（{} >= {}）", s, e)); }
    }
    cmd4(dchu, CMD4_FLEXI_WRITE, &[enabled as u8, s as u8, e as u8])?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    let after = get_flexi_charger(dchu);
    if after.enabled != enabled || (enabled && (after.start != s || after.stop != e)) {
        return Err(format!("充电窗口读回不一致：期望 {}/{}/{}，实际 {}/{}/{}",
            enabled, s, e, after.enabled, after.start, after.stop));
    }
    Ok(after)
}

#[derive(Debug, Clone, Default)]
pub struct KeyboardSetting {
    pub fn_lock: bool,
    pub win_key: bool,
    pub win_fn_swap: bool,
}

pub fn get_keyboard_setting(dchu: &Dchu) -> KeyboardSetting {
    let p1 = dchu.read_app_settings(1, 0, 256);
    KeyboardSetting {
        fn_lock: p1.get(0x24).copied().unwrap_or(2) == 1,
        win_key: p1.get(0x25).copied().unwrap_or(2) == 1,
        win_fn_swap: p1.get(0x26).copied().unwrap_or(2) == 1,
    }
}

/// 1=开/启用, 2=关/禁用（v6.1 实测），一帧写三项并回写 AppSettings 镜像后读回。
pub fn set_keyboard_setting(dchu: &Dchu, v: KeyboardSetting) -> Result<KeyboardSetting, String> {
    let arr = [v.fn_lock, v.win_key, v.win_fn_swap].map(|on| if on { 1u8 } else { 2u8 });
    cmd4(dchu, CMD4_KB_SET, &arr)?;
    dchu.write_app_settings(1, 0x24, &arr)?;
    let after = get_keyboard_setting(dchu);
    if after.fn_lock != v.fn_lock || after.win_key != v.win_key || after.win_fn_swap != v.win_fn_swap {
        return Err("键盘设置读回不一致".into());
    }
    Ok(after)
}

/// 原生 GPU 模式：1=iGPU 2=dGPU 3=MSHybrid 4=Dynamic
pub fn get_gpu_active_mode(dchu: &Dchu) -> (i32, i32) {
    let out = cmd4(dchu, CMD4_GPU_READ, &[]).unwrap_or_default();
    (out.first().copied().unwrap_or(0) as i32, out.get(1).copied().unwrap_or(0) as i32)
}

pub fn stage_gpu_mode(dchu: &Dchu, vendor_mode: i32) -> Result<(), String> {
    let (_, mask) = get_gpu_active_mode(dchu);
    if mask != 0 && (mask & (1 << (vendor_mode - 1).clamp(0, 3))) == 0 {
        return Err(format!("EC 不支持显卡模式 {}（mask=0x{:X}）", vendor_mode, mask));
    }
    cmd4(dchu, CMD4_GPU_WRITE, &[vendor_mode as u8])?;
    Ok(())
}

/// 读取 AppSettings page 2 的灯效镜像（唯一软件读回）。
pub fn get_led_mirror(dchu: &Dchu) -> Vec<u8> {
    dchu.read_app_settings(2, 0, 256)
}

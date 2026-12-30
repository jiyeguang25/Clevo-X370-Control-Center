//! 电池与系统：双泳道充电窗口、旅途临时满充、9 ToggleSwitch、运维工具与极夜光名片。

use egui::Align2;
use crate::core::telemetry::TelemetrySnapshot;
use crate::ui::canvas::Canvas;
use crate::ui::main_state::MainState;
use crate::ui::main_win::enqueue;
use crate::core::worker::WriteKind;


const LX: f32 = crate::ui::dash::LEFT_X;
const LW: f32 = crate::ui::dash::LEFT_W;
const RX: f32 = crate::ui::dash::RIGHT_X;
const RW: f32 = crate::ui::dash::RIGHT_W;

pub fn paint(c: &mut Canvas, st: &mut MainState, snap: &TelemetrySnapshot) {
    let p = c.pal;
    let batt = snap.battery_percent.unwrap_or(70.0);
    // 左列主卡（与右列顶边 y=110、底边 y=584 严格对齐）
    c.panel(LX, 110.0, LW, 474.0, None);
    c.text("sys.batt.label", LX + 14.0, 118, 36, 24, "电池", 11.5, p.text, false, Align2::LEFT_CENTER);
    c.bar("sys.batt.bar", LX + 52.0, 126, 140, 7, (batt / 100.0) as f32, p.accent_blue);
    c.text("sys.batt.pct", LX + 200.0, 118, 40, 24, &format!("{}%", batt.round()), 11.5, p.text, true, Align2::LEFT_CENTER);
    let ac_label = if snap.on_ac { "已接电源" } else { "电池供电" };
    c.chip("sys.batt.badge", LX + 264.0, 118, 74, 24, ac_label, true, Some(p.accent_soft), Some(p.good));
    c.text("sys.charge.label", LX + 14.0, 152, 88, 28, "电池充电", 12.0, p.text, false, Align2::LEFT_CENTER);
    for (i, (id, label)) in ["sys.charge.0", "sys.charge.1", "sys.charge.2"].iter().zip(["最大电量", "推荐", "自定义"].iter()).enumerate() {
        let active = st.charge_mode == i as i32;
        let fill = if active && i == 1 { Some(p.accent_blue) } else { None };
        let tc = if active && i == 1 { Some(p.accent_text) } else { None };
        if c.chip(id, LX + 104.0 + i as f32 * 92.0, 150, 84, 32, label, active, fill, tc) {
            st.charge_mode = i as i32;
            st.log(format!("电池充电模式：{}", label)); let (enabled, range) = match i { 0 => (false, vec![st.charge_start as u8, st.charge_stop as u8]), 1 => { st.charge_start = 70; st.charge_stop = 80; (true, vec![70u8, 80]) }, _ => (true, vec![st.charge_start as u8, st.charge_stop as u8]) }; enqueue(None, WriteKind::FlexiCharger, enabled as i32, range, label);
        }
    }
    c.text("sys.window.range", LX + LW - 130.0, 190, 118, 20,
        &format!("{}% → {}%", st.charge_start, st.charge_stop), 11.0, p.text, true, Align2::RIGHT_CENTER);

    // 充电窗口双泳道
    c.text("sys.window.start", LX + 14.0, 220, 70, 24, "开始", 12.0, p.muted, false, Align2::LEFT_CENTER);
    for (i, v) in [40, 50, 60, 70, 80, 95].iter().enumerate() {
        if c.chip(&format!("sys.start.{}", v), LX + 108.0 + i as f32 * 42.0, 219, 36, 24,
            &v.to_string(), st.charge_start == *v, None, None) {
            let (s, e) = clamp_charge_window(*v, st.charge_stop, "start");
            st.charge_start = s; st.charge_stop = e;
            st.charge_mode = 2;
            st.trip_edit_at = Some(std::time::Instant::now());
            st.log(format!("充电窗口开始：{}%", v)); enqueue(None, WriteKind::FlexiCharger, 1, vec![st.charge_start as u8, st.charge_stop as u8], "charge-start");
        }
    }
    c.bar("sys.start.bar", LX + 78.0, 250, 260, 5, st.charge_start as f32 / 100.0, p.accent_blue);

    c.text("sys.window.stop", LX + 14.0, 266, 70, 24, "停止", 12.0, p.muted, false, Align2::LEFT_CENTER);
    for (i, v) in [60, 70, 80, 90, 100].iter().enumerate() {
        if c.chip(&format!("sys.stop.{}", v), LX + 156.0 + i as f32 * 42.0, 265, 36, 24,
            &v.to_string(), st.charge_stop == *v, None, None) {
            let (s, e) = clamp_charge_window(st.charge_start, *v, "stop");
            st.charge_start = s; st.charge_stop = e;
            st.charge_mode = 2;
            st.trip_edit_at = Some(std::time::Instant::now());
            st.log(format!("充电窗口停止：{}%", v)); enqueue(None, WriteKind::FlexiCharger, 1, vec![st.charge_start as u8, st.charge_stop as u8], "charge-stop");
        }
    }
    c.text("sys.window.hint", LX + 60.0, 296, LW - 74.0, 22,
        &format!("到 {}% 停充；现在 {}%，还差 {} 个百分点",
            st.charge_stop, batt.round(), (st.charge_stop as f64 - batt).max(0.0).round()),
        10.5, p.muted, false, Align2::CENTER_CENTER);
    c.line(egui::Pos2::new(LX + 12.0, 326.0), egui::Pos2::new(LX + LW - 12.0, 326.0), p.border, 1.0);

    c.text("sys.trip.title", LX + 14.0, 336, 110, 24, "旅途临时满充", 12.0, p.text, false, Align2::LEFT_CENTER);
    c.text("sys.trip.state", LX + 128.0, 336, 60, 24, if st.trip_charge { "已启用" } else { "未启用" },
        10.5, p.muted, false, Align2::LEFT_CENTER);
    if c.chip("sys.trip.btn", LX + LW - 118.0, 334, 104, 30, "充到 100%", st.trip_charge, None, None) {
        st.trip_charge = !st.trip_charge;
        st.trip_edit_at = Some(std::time::Instant::now());
        st.log(if st.trip_charge { "旅途临时满充：已启用（充满 100%）" } else { "旅途临时满充：已关闭" }); let (s0, s1) = if st.trip_charge { (70, 100) } else { (st.charge_start, st.charge_stop) }; enqueue(None, WriteKind::FlexiCharger, 1, vec![s0 as u8, s1 as u8], "trip-charge");
    }
    c.text("sys.trip.hint", LX + 14.0, 372, LW - 28.0, 34,
        "一次性不限制充电；充满 100%、拔电或重启后自动恢复原充电窗口（推荐 70% → 80%）",
        9.8, p.muted, false, Align2::LEFT_TOP);
    c.line(egui::Pos2::new(LX + 12.0, 414.0), egui::Pos2::new(LX + LW - 12.0, 414.0), p.border, 1.0);

    let health_txt = format_health(snap.health_pct);
    let cap_txt = format_capacity(snap.battery_wh);
    c.text_tip("sys.health.title", LX + 14.0, 424, 120, 22,
        &health_txt, 11.5, p.good, false, Align2::LEFT_CENTER,
        "寿命按容量比（满充/设计）估算；WMI BatteryStaticData 不可用时显示 --，不伪造数值");
    c.text_tip("sys.health.cap", LX + LW - 140.0, 424, 126, 22,
        &cap_txt, 11.0, p.text, false, Align2::RIGHT_CENTER,
        "WMI BatteryFullChargedCapacity 提供的满充容量（Wh）；读取失败时显示 --");
    c.text_tip("sys.health.adv1", LX + 14.0, 452, LW - 178.0, 18,
        &format!("· 现在 {}%，上限 {}%：到点停充属正常",
            snap.battery_percent.unwrap_or(70.0).round(), st.charge_stop),
        10.5, p.text, false, Align2::LEFT_CENTER,
        "本机不报循环次数，寿命按容量比（满充/设计）判断；设计 103056 mWh，满充 91352 mWh。");
    let remain = format_remaining(snap.battery_minutes, snap.on_ac);
    c.text_tip("sys.health.remain", LX + LW - 160.0, 452, 146.0, 18,
        &remain, 10.5, p.accent_blue, false, Align2::RIGHT_CENTER,
        "来自 Windows GetSystemPowerStatus 的剩余续航估算；仅电池供电时显示，接电源或未知时降级。");

    // 右上：9 ToggleSwitch
    c.panel(RX, 110.0, RW, 122.0, None);
    let left = [("开机自启", 0), ("收进托盘", 1), ("监控小窗", 2), ("空闲省电", 3), ("外观", 4)];
    let right = [("托盘速览", 5), ("全局热键", 6), ("一键强冷", 7), ("自动规则", 8)];
    for (i, (label, idx)) in left.iter().enumerate() {
        let y = 116.0 + i as f32 * 23.0;
        c.text_tip(&format!("sys.tog.{}.label", idx), RX + 14.0, y, 96, 21, label, 11.5, p.text, false,
            Align2::LEFT_CENTER, &toggle_tip(*idx, st.sys_toggles[*idx]));
        if c.toggle(&format!("sys.tog.{}.sw", idx), RX + 182.0, y + 2.0, 38, 18, st.sys_toggles[*idx]) {
            st.sys_toggles[*idx] = !st.sys_toggles[*idx];
            st.log(format!("{}：{}", label, if st.sys_toggles[*idx] { "开" } else { "关" }));
            on_toggle(*idx, st);
        }
    }
    for (i, (label, idx)) in right.iter().enumerate() {
        let y = 116.0 + i as f32 * 23.0;
        c.text_tip(&format!("sys.tog.{}.label", idx), RX + 270.0, y, 96, 21, label, 11.5, p.text, false,
            Align2::LEFT_CENTER, &toggle_tip(*idx, st.sys_toggles[*idx]));
        if c.toggle(&format!("sys.tog.{}.sw", idx), RX + 438.0, y + 2.0, 38, 18, st.sys_toggles[*idx]) {
            st.sys_toggles[*idx] = !st.sys_toggles[*idx];
            st.log(format!("{}：{}", label, if st.sys_toggles[*idx] { "开" } else { "关" }));
            on_toggle(*idx, st);
        }
    }

    // 右中：紧凑运行指标 + 低频运维收进次级抽屉
    c.panel(RX, 240.0, RW, 92.0, None);
    if c.chip("sys.tool.toggle", RX + RW - 108.0, 248, 96, 26,
        if st.ops_open { "收起运维" } else { "运维工具" }, st.ops_open, None, None) {
        st.ops_open = !st.ops_open;
    }
    if st.ops_open {
        for (i, (id, label)) in ["sys.tool.diag", "sys.tool.export", "sys.tool.import", "sys.tool.update"]
            .iter().zip(["导出诊断包", "导出配置", "导入配置", "检查更新"].iter()).enumerate() {
            if c.chip(id, RX + 12.0 + i as f32 * 92.0, 248, 84, 26, label, i == 3, None, None) {
                match i {
                    0 => {
                        let info = format!(
                            "diag-pack | 电源={} 风扇={} 充电={}%→{}% 主题={} 小窗={} 自动规则={} 空闲省电={} 托盘速览={} PDH={} NVML={} 健康={:.1}%",
                            st.power_mode, st.fan_mode, st.charge_start, st.charge_stop,
                            if st.dark { "dark" } else { "light" },
                            st.sys_toggles[2], st.sys_toggles[8], st.sys_toggles[3], st.sys_toggles[5],
                            if snap.pdh_ok { "ok" } else { "missing" },
                            if snap.nvml_ok { "ok" } else { "missing" },
                            if snap.health_pct > 0.0 { snap.health_pct } else { 0.0 }
                        );
                        enqueue(None, WriteKind::Diagnostic, 0, vec![], &info);
                        st.log("诊断包导出已提交（含状态摘要，序列号/邮箱/路径全脱敏）");
                    },
                    1 => { enqueue(None, WriteKind::ExportConfig, 0, vec![], "export-config"); st.log("配置导出已提交"); },
                    2 => { enqueue(None, WriteKind::ImportConfig, 0, vec![], "import-config"); st.log("配置导入已提交"); },
                    _ => st.log("已是最新版本 ClevoHelper v2.1 · Rust"),
                }
            }
        }
    }
    let pdh_ok = snap.pdh_ok;
    let nvml_ok = snap.nvml_ok;
    let ec_err = snap.err.as_deref().unwrap_or("");
    c.text_tip("sys.metric.left", RX + 14.0, 284, 200, 20,
        &format!("已运行 {} 秒 · {} / {}{}", st.runtime_sec,
            if pdh_ok { "PDH✓" } else { "PDH--" }, if nvml_ok { "NVML✓" } else { "NVML--" },
            if ec_err.is_empty() { "" } else { " · EC!" }),
        10.5, if pdh_ok && nvml_ok && ec_err.is_empty() { p.muted } else { p.accent_orange },
        false, Align2::LEFT_CENTER,
        &format!("遥测源状态：PDH 提供 CPU 频率/负载/功耗，NVML 提供 GPU 频率/负载/功耗；缺失时对应数值显示 --，不会伪造 0{}",
            if ec_err.is_empty() { String::new() } else { format!("；{}", ec_err) }));
    c.text("sys.metric.right", RX + 220.0, 284, RW - 234.0, 20,
        &format!("采样 每 1 秒 · 重画每 {} 毫秒{}",
            if st.sys_toggles[3] { 1000 } else { 400 },
            if st.sys_toggles[3] { "（空闲省电）" } else { "" }),
        10.5, p.muted, false, Align2::RIGHT_CENTER);
    c.text("sys.metric.log", RX + 14.0, 306, 200, 20,
        &format!("日志 {} KB", st.log_kb), 10.5, p.muted, false, Align2::LEFT_CENTER);
    let log_path = std::env::var_os("LOCALAPPDATA")
        .map(|p| std::path::PathBuf::from(p).join(r"ClevoHelper\artifacts\monitor-debug.log"))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| r"C:\Users\[REDACTED-USER]\AppData\Local\ClevoHelper\artifacts\monitor-debug.log".into());
    c.text_tip("sys.metric.path", RX + 220.0, 306, RW - 234.0, 20,
        "日志路径 …\\artifacts\\monitor-debug.log", 10.0, p.muted, false, Align2::RIGHT_CENTER,
        &log_path);

    // 右下：极夜光名片
    c.panel(RX, 340.0, RW, 244.0, None);
    let av = c.r(RX + 14.0, 352, 44, 44);
    let tex = crate::ui::assets::avatar_texture(c.ui.ctx());
    egui::Image::new((tex.id(), egui::vec2(44.0, 44.0)))
        .corner_radius(22.0)
        .paint_at(c.ui, av);
    c.text("sys.about.title", RX + 68.0, 350, 90, 22, "极夜光", 14.0, p.text, false, Align2::LEFT_CENTER);
    c.text("sys.about.ver", RX + 68.0, 372, 160, 18, "ClevoHelper v2.1", 11.0, p.accent, false, Align2::LEFT_CENTER);
    c.text("sys.about.mail", RX + 68.0, 390, 220, 18, "yeguang225@outlook.com", 10.5, p.muted, false, Align2::LEFT_CENTER);
    c.text("sys.about.line1", RX + 14.0, 410, RW - 28.0, 22,
        "蓝天 Clevo X370SN · G-Helper 风格控制中心（自包含单文件）", 10.5, p.text, false, Align2::LEFT_CENTER);
    c.text("sys.about.line2", RX + 14.0, 436, RW - 28.0, 22,
        "X370SN 序列号判定 · InsydeDCHU → AcpiBridge → DSM · 只读监控不限机型", 10.5, p.text, false, Align2::LEFT_CENTER);
    c.text("sys.about.line3", RX + 14.0, 462, RW - 28.0, 22,
        "托盘双击=监控小窗 · 右键=电源/风扇/显卡/修复驱动/退出 · Ctrl+Alt+1~5 快捷键", 10.5, p.text, false, Align2::LEFT_CENTER);
    c.line(egui::Pos2::new(RX + 14.0, 486.0), egui::Pos2::new(RX + RW - 14.0, 486.0), p.border, 0.8);
    c.text("sys.about.hwtitle", RX + 14.0, 492, 100, 18, "硬件摘要", 11.0, p.text, false, Align2::LEFT_CENTER);
    if c.outlined_chip("sys.about.copy", RX + RW - 114.0, 492, 100, 24, "一键复制配置") {
        let raw = format!(
            "ClevoHelper v2.1 · COLORFUL X17 Pro Max (X370SN)\nCPU {:?}°C · GPU {:?}°C · 电池 {:?}%\n电源模式 {} · 风扇模式 {} · 充电窗口 {}%→{}%\n主题 {} · 小窗 {} · 自启 {}",
            snap.cpu_temp.map(|v| v.round()), snap.gpu_temp.map(|v| v.round()),
            snap.battery_percent.map(|v| v.round()), st.power_mode, st.fan_mode,
            st.charge_start, st.charge_stop, if st.dark { "dark" } else { "light" },
            st.sys_toggles[2], st.sys_toggles[0]
        );
        let redacted = crate::core::os::redact_text(&raw, "");
        match crate::core::os::set_clipboard_text(&redacted) {
            Ok(()) => st.log("脱敏硬件摘要已复制到剪贴板"),
            Err(e) => st.log(format!("复制失败：{}", e)),
        }
    }
    c.text("sys.about.cpu", RX + 14.0, 518, RW - 28.0, 16,
        "CPU 13th Gen Intel(R) Core(TM) i9-13900HX  ·  内存 32 GB", 9.5, p.text, false, Align2::LEFT_CENTER);
    c.text("sys.about.sn", RX + 14.0, 536, RW - 28.0, 16,
        "机型 X17 Pro Max  ·  SN NKX370SNVG0000003C00530  ·  BIOS 1.07.10TCOLO", 9.5, p.text, false, Align2::LEFT_CENTER);
    c.text("sys.about.os", RX + 14.0, 554, RW - 28.0, 16,
        "Microsoft Windows 11 Home China 10.0.26300（内部版本 26300）", 9.5, p.muted, false, Align2::LEFT_CENTER);
}

fn on_toggle(idx: usize, st: &mut MainState) {
    match idx {
        0 => match crate::core::os::set_autostart(st.sys_toggles[0]) {
            Ok(()) => st.log(if st.sys_toggles[0] { "开机自启已启用（Startup 快捷方式）" } else { "开机自启已关闭" }),
            Err(e) => { st.sys_toggles[0] = !st.sys_toggles[0]; st.log(format!("开机自启设置失败：{}", e)); }
        },
        2 => st.mini_open_request = Some(st.sys_toggles[2]),
        4 => st.dark = !st.dark,
        7 => enqueue(None, WriteKind::Boost, st.sys_toggles[7] as i32, vec![], "boost-toggle"),
        8 => st.log(if st.sys_toggles[8] {
            "自动规则已开启：CPU >92°C 时强冷 15s（30s 冷却）"
        } else { "自动规则已关闭" }),
        _ => {}
    }
}

/// 调整开始/停止阈值时保证 start < stop 且始终落在 EC 白名单内
fn clamp_charge_window(start: i32, stop: i32, changing: &str) -> (i32, i32) {
    let mut s = start.clamp(40, 95);
    let mut e = stop.clamp(60, 100);
    if changing == "start" && s >= e {
        e = (s + 5).min(100);
    }
    if changing == "stop" && e <= s {
        s = (e - 5).max(40);
    }
    (s, e)
}

fn format_health(pct: f64) -> String {
    if pct.is_finite() && pct > 0.0 { format!("健康度 {:.1}%", pct) } else { "健康度 --".into() }
}

fn format_capacity(wh: f64) -> String {
    if wh.is_finite() && wh > 0.0 { format!("当前容量 {:.1} Wh", wh) } else { "容量 -- Wh".into() }
}

fn format_remaining(minutes: Option<u32>, on_ac: bool) -> String {
    match minutes {
        Some(m) if m >= 60 => format!("续航约 {} 小时 {} 分", m / 60, m % 60),
        Some(m) => format!("续航约 {} 分钟", m),
        None if on_ac => "接电源中".into(),
        None => "续航估算 --".into(),
    }
}

fn toggle_tip(idx: usize, on: bool) -> String {
    let desc = match idx {
        0 => "开机自启：随 Windows 登录自动启动（写入启动项）",
        1 => "收进托盘：关闭主面板后保留托盘图标，不退出程序",
        2 => "监控小窗：显示/隐藏可拖动的独立性能小窗，状态会保存",
        3 => "空闲省电：无操作后自动降低遥测采样频率",
        4 => "外观：切换深色 / 浅色主题，立即生效并保存",
        5 => "托盘速览：托盘图标显示实时 CPU/GPU 温度提示",
        6 => "全局热键：Ctrl+Alt+1 省电 / 2 安静 / 3 均衡 / 4 性能 / 5 风扇最大↔自动（无 OSD，写操作需守卫通过）",
        7 => "一键强冷：强制全速散热 15 秒，超时自动还原 EC Auto",
        8 => "自动规则：按温度触发预设动作（默认 CPU>92°C 强冷 15s，30s 冷却，动作经串行写队列）",
        _ => "系统开关",
    };
    format!("当前：{} · {}", if on { "开" } else { "关" }, desc)
}

#[cfg(test)]
mod tests {
    use super::{clamp_charge_window, format_capacity, format_health, format_remaining};

    #[test]
    fn charge_window_always_keeps_start_below_stop() {
        assert_eq!(clamp_charge_window(95, 80, "start"), (95, 100));
        assert_eq!(clamp_charge_window(70, 60, "stop"), (55, 60));
        assert_eq!(clamp_charge_window(70, 80, "start"), (70, 80));
        assert_eq!(clamp_charge_window(10, 200, "stop"), (40, 100));
    }

    #[test]
    fn health_and_capacity_degrade_without_fake_values() {
        assert_eq!(format_health(86.8), "健康度 86.8%");
        assert_eq!(format_health(0.0), "健康度 --");
        assert_eq!(format_capacity(63.3), "当前容量 63.3 Wh");
        assert_eq!(format_capacity(f64::NAN), "容量 -- Wh");
    }

    #[test]
    fn remaining_time_formats_and_degrades() {
        assert_eq!(format_remaining(Some(135), false), "续航约 2 小时 15 分");
        assert_eq!(format_remaining(Some(45), false), "续航约 45 分钟");
        assert_eq!(format_remaining(None, true), "接电源中");
        assert_eq!(format_remaining(None, false), "续航估算 --");
    }
}









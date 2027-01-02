//! 唯一串行写队列（crossbeam-channel 单消费者）+ 读回校验 + 强冷 15s 看门狗。
//! 所有写入口经 ModelGuard；协议逐字节对齐 PowerShell v6.1 / ControlCenter30。

use crossbeam_channel::{unbounded, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::dchu::Dchu;
use super::hid_led::HidLed;
use super::os;
use super::protocol::{self, SUB_FAN_MODE, SUB_LOAD_FAN_DEFAULTS, SUB_POWER_MODE};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteKind {
    Power, Fan, Curve, Gpu, Led, LedMirror, FlexiCharger, Keyboard, PowerPlan,
    Touchpad, NumLock, Brightness, FanDefaults,
    Boost, Restore, Diagnostic, ExportConfig, ImportConfig, BatteryReport,
}

#[derive(Debug, Clone)]
pub struct WriteCommand {
    pub kind: WriteKind,
    pub mode: i32,
    pub frame: Vec<u8>,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct LastWriteResult {
    pub ok: bool,
    pub message: String,
    pub at: Instant,
    pub kind: WriteKind,
}

#[derive(Clone, Copy)]
struct StartState { power_mode: i32, fan_mode: i32 }

pub struct Worker {
    tx: Sender<WriteCommand>,
    pub last_write: Arc<Mutex<Option<LastWriteResult>>>,
    pub boost_active: Arc<Mutex<bool>>,
    handle: Option<std::thread::JoinHandle<()>>,
    stop: Arc<Mutex<bool>>,
}

impl Worker {
    pub fn start(dchu: Arc<Dchu>) -> Self {
        let (tx, rx): (Sender<WriteCommand>, Receiver<WriteCommand>) = unbounded();
        let last_write = Arc::new(Mutex::new(None));
        let boost_active = Arc::new(Mutex::new(false));
        let stop = Arc::new(Mutex::new(false));
        let stop_c = stop.clone();
        let dchu_c = dchu.clone();
        let last_c = last_write.clone();
        let boost_c = boost_active.clone();

        let handle = std::thread::spawn(move || {
            let mut boost_deadline: Option<Instant> = None;
            let mut saved_fan_mode: i32 = 0;
            let mut fail_streak = 0u32;
            let mut led_hid_error: Option<String> = None;
            let mut power_error: Option<String> = None;
            let start_state = StartState {
                power_mode: dchu_c.read_app_settings(1, 1, 1).first().copied().unwrap_or(2) as i32,
                fan_mode: dchu_c.read_app_settings(4, 5, 1).first().copied().unwrap_or(0) as i32,
            };
            loop {
                if *stop_c.lock().unwrap() { break; }
                // 15 秒强冷看门狗（超时强制还原原风扇模式）
                if boost_deadline.map(|d| Instant::now() >= d).unwrap_or(false) {
                    let restored = protocol::write_wmi_mode(&dchu_c, SUB_FAN_MODE, saved_fan_mode, 4, 5);
                    *boost_c.lock().unwrap() = false;
                    boost_deadline = None;
                    let ok = matches!(restored, Ok(true));
                    let message = match restored {
                        Ok(true) => "强冷 15s 超时，已还原原风扇模式".into(),
                        Ok(false) => "强冷 15s 超时，风扇模式读回不一致（请手动切回自动）".into(),
                        Err(e) => format!("强冷 15s 超时，还原失败：{}", e),
                    };
                    *last_c.lock().unwrap() = Some(LastWriteResult {
                        ok, message, at: Instant::now(), kind: WriteKind::Boost,
                    });
                }
                let cmd = match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(c) => c,
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                    Err(_) => break,
                };
                let mut res = execute(&dchu_c, &cmd, &boost_c, &mut boost_deadline, &mut saved_fan_mode, start_state);
                // HID 帧与 AppSettings 镜像分两条命令入队；镜像成功不能掩盖前一条 HID 失败，
                // 否则底栏会误报“灯效已下发”。把 HID 失败合并进镜像结果里。
                if cmd.kind == WriteKind::Led {
                    led_hid_error = if res.ok { None } else { Some(res.message.clone()) };
                } else if cmd.kind == WriteKind::LedMirror {
                    if let Some(e) = led_hid_error.take() {
                        let mirror_ok = res.ok;
                        res.ok = false;
                        res.message = if mirror_ok {
                            format!("HID 灯效写入失败：{e}")
                        } else {
                            format!("HID 灯效写入失败：{e}；镜像写入也失败：{}", res.message)
                        };
                    }
                }
                // 点击性能档会连续入队 Power + PowerPlan；EC 电源写入失败不能被
                // 随后的 Windows 电源计划切换成功掩盖。
                if cmd.kind == WriteKind::Power {
                    power_error = if res.ok { None } else { Some(res.message.clone()) };
                } else if cmd.kind == WriteKind::PowerPlan {
                    if let Some(e) = power_error.take() {
                        let plan_ok = res.ok;
                        res.ok = false;
                        res.message = if plan_ok {
                            format!("EC 电源模式写入失败：{e}")
                        } else {
                            format!("EC 电源模式写入失败：{e}；Windows 电源计划也失败：{}", res.message)
                        };
                    }
                }
                fail_streak = if res.ok { 0 } else { (fail_streak + 1).min(u32::MAX) };
                if fail_streak >= 3 {
                    res.message.push_str(&format!("（连续失败 {} 次，请检查驱动/权限）", fail_streak));
                }
                *last_c.lock().unwrap() = Some(res);
            }
            // 退出兜底：若强冷仍激活，还原风扇模式并如实回填最后写入结果
            if *boost_c.lock().unwrap() {
                let restored = protocol::write_wmi_mode(&dchu_c, SUB_FAN_MODE, saved_fan_mode, 4, 5);
                *last_c.lock().unwrap() = Some(LastWriteResult {
                    ok: matches!(restored, Ok(true)),
                    message: match restored {
                        Ok(true) => "退出时已还原强冷前的风扇模式".into(),
                        Ok(false) => "退出时风扇模式读回不一致，请手动切回自动".into(),
                        Err(e) => format!("退出时还原风扇模式失败：{}", e),
                    },
                    at: Instant::now(), kind: WriteKind::Boost,
                });
            }
        });
        Self { tx, last_write, boost_active, handle: Some(handle), stop }
    }

    pub fn enqueue(&self, cmd: WriteCommand) -> Result<(), String> {
        self.tx.send(cmd).map_err(|e| e.to_string())
    }

    pub fn sender(&self) -> Sender<WriteCommand> { self.tx.clone() }
}

fn settings_dir() -> std::path::PathBuf {
    super::settings::settings_path().parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

/// 原子替换配置：先写临时文件，失败时从备份恢复，避免半写损坏 settings.json
fn atomic_write_config(dst: &std::path::Path, tmp: &std::path::Path, backup: &std::path::Path, data: &str) -> Result<(), String> {
    std::fs::write(tmp, data).map_err(|e| format!("写入临时配置失败：{}", e))?;
    let had_backup = std::fs::copy(dst, backup).is_ok();
    if let Err(e) = std::fs::remove_file(dst) {
        let _ = std::fs::remove_file(tmp);
        return Err(format!("替换旧配置失败：{}", e));
    }
    if let Err(e) = std::fs::rename(tmp, dst) {
        if had_backup { let _ = std::fs::copy(backup, dst); }
        let _ = std::fs::remove_file(tmp);
        return Err(format!("原子替换配置失败：{}", e));
    }
    Ok(())
}

/// 导入配置强类型校验：剥离导出元数据，按 Settings 默认值补齐并规范为 PascalCase
fn canonicalize_import(data: &[u8]) -> Result<String, String> {
    let mut val: serde_json::Value = serde_json::from_slice(data)
        .map_err(|_| "不是合法 JSON".to_string())?;
    if !val.is_object() { return Err("配置顶层必须是 JSON 对象".into()); }
    if super::settings::has_case_duplicate_keys(&val) {
        return Err("配置含大小写重复键，可能被 PowerShell 拒绝".into());
    }
    if let Some(ver) = val.get("ExportVersion").or_else(|| val.get("export_version")).and_then(|v| v.as_str()) {
        let major = ver.split('.').next().unwrap_or("");
        if major != env!("CARGO_PKG_VERSION").split('.').next().unwrap_or("") {
            return Err(format!("配置导出版本 {} 与当前主版本不兼容", ver));
        }
    }
    if let Some(obj) = val.as_object_mut() {
        obj.remove("ExportVersion");
        obj.remove("ExportedBy");
        obj.remove("export_version");
        obj.remove("exported_by");
    }
    let mut s: super::settings::Settings = serde_json::from_value(val)
        .map_err(|_| "字段类型与 settings.json 不兼容".to_string())?;
    s.sanitize();
    s.to_canonical_string()
}

/// 写前参数白名单：拦截越界模式/温度/充电窗口，避免异常帧进入 EC/HID
fn validate_cmd(cmd: &WriteCommand) -> Result<(), String> {
    match cmd.kind {
        WriteKind::Power if !(0..=3).contains(&cmd.mode) => Err(format!("电源模式越界：{}", cmd.mode)),
        WriteKind::Fan if !(0..=6).contains(&cmd.mode) => Err(format!("风扇模式越界：{}", cmd.mode)),
        WriteKind::PowerPlan if !(0..=2).contains(&cmd.mode) => Err(format!("电源计划越界：{}", cmd.mode)),
        WriteKind::Gpu if !(1..=4).contains(&cmd.mode) => Err(format!("显卡模式越界：{}", cmd.mode)),
        WriteKind::Brightness if !(0..=100).contains(&cmd.mode) => Err(format!("亮度越界：{}%", cmd.mode)),
        WriteKind::FlexiCharger => {
            let start = cmd.frame.first().copied().unwrap_or(0) as i32;
            let stop = cmd.frame.get(1).copied().unwrap_or(0) as i32;
            if !(40..=95).contains(&start) || !(60..=100).contains(&stop) || start >= stop {
                Err(format!("充电窗口非法：{}%→{}%", start, stop))
            } else { Ok(()) }
        }
        WriteKind::Curve if cmd.frame.len() >= 24 => {
            let t2 = cmd.frame[2] as i32;
            let t3 = cmd.frame[4] as i32;
            if !(40..=100).contains(&t2) || !(40..=100).contains(&t3) || t3 <= t2 {
                Err(format!("曲线温度节点非法：{}°C / {}°C", t2, t3))
            } else { Ok(()) }
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{validate_cmd, WriteCommand, WriteKind};

    fn cmd(kind: WriteKind, mode: i32, frame: Vec<u8>) -> WriteCommand {
        WriteCommand { kind, mode, frame, label: "test".into() }
    }

    #[test]
    fn mode_bounds_are_enforced() {
        assert!(validate_cmd(&cmd(WriteKind::Power, 2, vec![])).is_ok());
        assert!(validate_cmd(&cmd(WriteKind::Power, 9, vec![])).is_err());
        assert!(validate_cmd(&cmd(WriteKind::Fan, 6, vec![])).is_ok());
        assert!(validate_cmd(&cmd(WriteKind::Fan, -1, vec![])).is_err());
        assert!(validate_cmd(&cmd(WriteKind::Brightness, 100, vec![])).is_ok());
        assert!(validate_cmd(&cmd(WriteKind::Brightness, 101, vec![])).is_err());
        assert!(validate_cmd(&cmd(WriteKind::Gpu, 1, vec![])).is_ok());
        assert!(validate_cmd(&cmd(WriteKind::Gpu, 0, vec![])).is_err());
    }

    #[test]
    fn charger_window_requires_start_before_stop() {
        assert!(validate_cmd(&cmd(WriteKind::FlexiCharger, 1, vec![70, 80])).is_ok());
        assert!(validate_cmd(&cmd(WriteKind::FlexiCharger, 1, vec![80, 70])).is_err());
        assert!(validate_cmd(&cmd(WriteKind::FlexiCharger, 1, vec![30, 80])).is_err());
        assert!(validate_cmd(&cmd(WriteKind::FlexiCharger, 1, vec![70, 110])).is_err());
    }

    #[test]
    fn curve_frame_temperature_nodes_are_validated() {
        let mut f = vec![0u8; 24];
        f[2] = 60; f[4] = 85;
        assert!(validate_cmd(&cmd(WriteKind::Curve, 0, f.clone())).is_ok());
        f[4] = 50;
        assert!(validate_cmd(&cmd(WriteKind::Curve, 0, f.clone())).is_err());
        f[4] = 120;
        assert!(validate_cmd(&cmd(WriteKind::Curve, 0, f)).is_err());
    }

    #[test]
    fn atomic_write_config_replaces_and_backs_up() {
        let dir = std::env::temp_dir().join(format!("clevo-atomic-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let dst = dir.join("settings.json");
        let tmp = dir.join("settings.json.tmp");
        let bak = dir.join("settings.json.bak");
        std::fs::write(&dst, "OLD").unwrap();
        super::atomic_write_config(&dst, &tmp, &bak, "NEW").unwrap();
        assert_eq!(std::fs::read_to_string(&dst).unwrap(), "NEW");
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "OLD");
        assert!(!tmp.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_strips_metadata_and_outputs_canonical_pascal_case() {
        let raw = br#"{"Theme":"light","MiniOpacity":75,"ExportVersion":"2.0.0","ExportedBy":"ClevoHelper Rust"}"#;
        let out = super::canonicalize_import(raw).unwrap();
        assert!(out.contains("\"Theme\": \"light\""));
        assert!(out.contains("\"MiniOpacity\": 75"));
        assert!(!out.contains("ExportVersion"));
        assert!(!out.contains("ExportedBy"));
        assert!(!out.contains("\"theme\""));
    }

    #[test]
    fn import_rejects_invalid_json_and_wrong_types() {
        assert!(super::canonicalize_import(b"not json").is_err());
        assert!(super::canonicalize_import(br#"[]"#).is_err());
        assert!(super::canonicalize_import(br#"{"Theme":12345}"#).is_err());
        assert!(super::canonicalize_import(br#"{"Theme":"light","theme":"dark"}"#).is_err());
        assert!(super::canonicalize_import(br#"{"ExportVersion":"9.0.0","Theme":"light"}"#).is_err());
        assert!(super::canonicalize_import(br#"{"ExportVersion":"2.0.0","Theme":"light"}"#).is_ok());
    }

    #[test]
    #[ignore = "真机诊断：按 UI 顺序执行 Power + PowerPlan 并还原"]
    fn real_power_sequence_diagnostic() {
        use super::Worker;
        use crate::core::dchu::Dchu;
        use std::sync::Arc;
        use std::time::Duration;
        let local = std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA");
        let dll = std::path::PathBuf::from(local).join("ClevoHelper").join("lib").join("InsydeDCHU.dll");
        let guard = crate::core::guard::ModelGuard::new(&[]);
        let dchu = Arc::new(Dchu::load(&dll, guard).expect("load dchu"));
        let orig = dchu.read_app_settings(1, 1, 1).first().copied().unwrap_or(3) as i32;
        let target = if orig == 3 { 2 } else { 3 };
        let plan = match target { 1 => 0, 2 => 2, _ => 1 };
        let worker = Worker::start(dchu.clone());
        worker.enqueue(WriteCommand { kind: WriteKind::Power, mode: target, frame: vec![], label: "diag".into() }).unwrap();
        worker.enqueue(WriteCommand { kind: WriteKind::PowerPlan, mode: plan, frame: vec![], label: "diag".into() }).unwrap();
        std::thread::sleep(Duration::from_millis(2500));
        println!("target={target} plan={plan} last={:?}", worker.last_write.lock().unwrap().clone().map(|r| (r.ok, r.message)));
        worker.enqueue(WriteCommand { kind: WriteKind::Power, mode: orig, frame: vec![], label: "restore".into() }).unwrap();
        worker.enqueue(WriteCommand { kind: WriteKind::PowerPlan, mode: 1, frame: vec![], label: "restore".into() }).unwrap();
        std::thread::sleep(Duration::from_millis(2500));
        println!("restore last={:?} final={:?}", worker.last_write.lock().unwrap().clone().map(|r| (r.ok, r.message)), dchu.read_app_settings(1, 1, 1));
    }

    #[test]
    #[ignore = "真机诊断：按 UI 顺序写入静音曲线并打印每一步返回码/读回，结束恢复 Auto"]
    fn real_fan_curve_diagnostic() {
        use super::Worker;
        use crate::core::dchu::Dchu;
        use std::sync::Arc;
        use std::time::Duration;
        let local = std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA");
        let dll = std::path::PathBuf::from(local).join("ClevoHelper").join("lib").join("InsydeDCHU.dll");
        let guard = crate::core::guard::ModelGuard::new(&[]);
        let dchu = Arc::new(Dchu::load(&dll, guard).expect("load dchu"));
        let orig_mode = dchu.read_app_settings(4, 5, 1).first().copied().unwrap_or(0) as i32;
        let b13 = dchu.get_buffer(13, 256);
        println!("orig fan_mode(page4[5])={orig_mode} block13[16..24]={:?}", &b13[16..24]);
        println!("raw set_data(121, [6,0,0,1]) rc={:?}", dchu.set_data(121, &[6, 0, 0, 1]));
        println!("raw write_app(4,5,[6]) rc={:?} readback={:?}", dchu.write_app_settings(4, 5, &[6]), dchu.read_app_settings(4, 5, 1));
        let w6 = crate::core::protocol::write_wmi_mode(&dchu, 1, 6, 4, 5);
        println!("write_wmi_mode(sub=1,value=6,page=4,off=5)={w6:?} readback={:?}", dchu.read_app_settings(4, 5, 1));
        let _ = crate::core::protocol::write_wmi_mode(&dchu, 1, orig_mode, 4, 5);
        let worker = Worker::start(dchu.clone());
        let frame = crate::core::protocol::build_curve_frame(55, 30, 85, 45);
        println!("frame[0..8]={:?} slopes={:?}", &frame[..8], &frame[0x0E..0x14]);
        worker.enqueue(WriteCommand { kind: WriteKind::Curve, mode: 0, frame, label: "diag-silent".into() }).unwrap();
        std::thread::sleep(Duration::from_millis(3000));
        let lw = worker.last_write.lock().unwrap().clone().map(|r| (r.ok, r.message));
        let b13b = dchu.get_buffer(13, 256);
        println!("curve last={lw:?}");
        println!("after curve: fan_mode={:?} block13[16..24]={:?}", dchu.read_app_settings(4, 5, 1), &b13b[16..24]);
        worker.enqueue(WriteCommand { kind: WriteKind::Fan, mode: orig_mode, frame: vec![], label: "diag-restore".into() }).unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        println!("restore last={:?} fan_mode={:?}", worker.last_write.lock().unwrap().clone().map(|r| (r.ok, r.message)), dchu.read_app_settings(4, 5, 1));
    }
}

fn execute(
    dchu: &Dchu, cmd: &WriteCommand,
    boost: &Arc<Mutex<bool>>,
    deadline: &mut Option<Instant>,
    saved_fan: &mut i32,
    start_state: StartState,
) -> LastWriteResult {
    let at = Instant::now();
    let mk = |ok, message: String| LastWriteResult { ok, message, at, kind: cmd.kind.clone() };
    if cmd.kind == WriteKind::BatteryReport {
        return match os::generate_battery_report() {
            Ok(msg) => mk(true, msg),
            Err(e) => mk(false, e),
        };
    }
    if let Err(e) = dchu.guard.ensure_write() { return mk(false, e); }
    if let Err(e) = validate_cmd(cmd) { return mk(false, e); }

    match cmd.kind {
        WriteKind::Power => match protocol::write_wmi_mode(dchu, SUB_POWER_MODE, cmd.mode, 1, 1) {
            Ok(true) => mk(true, format!("电源模式 → {}（AppSettings 读回一致）", cmd.label)),
            Ok(false) => mk(false, format!("电源模式 {} 写回不一致，已拒绝", cmd.mode)),
            Err(e) => mk(false, e),
        },
        WriteKind::Fan => match protocol::write_wmi_mode(dchu, SUB_FAN_MODE, cmd.mode, 4, 5) {
            Ok(true) => mk(true, format!("风扇模式 → {}（AppSettings 读回一致）", cmd.label)),
            Ok(false) => mk(false, format!("风扇模式 {} 写回不一致", cmd.mode)),
            Err(e) => mk(false, e),
        },
        WriteKind::PowerPlan => match os::set_power_plan(cmd.mode) {
            Ok(()) => mk(true, format!("Windows 电源计划 → {}（powercfg 生效）", cmd.label)),
            Err(e) => mk(false, e),
        },
        WriteKind::FanDefaults => match dchu.set_data(121, &[0, 0, 0, SUB_LOAD_FAN_DEFAULTS]) {
            Ok(_) => mk(true, "已载入 EC 默认风扇表".into()),
            Err(e) => mk(false, e),
        },
        WriteKind::Curve => {
            if cmd.frame.len() < 24 || cmd.frame.iter().all(|&b| b == 0) {
                return mk(false, "全零帧会触发 fail-safe 满速，拒绝写入".into());
            }
            let mut out = [0u8; 256];
            match dchu.set_data_ex(14, &cmd.frame, &mut out) {
                Ok(rc) if rc == 14 => {}
                Ok(rc) => return mk(false, format!("block-14 写入被拒 rc=0x{:X}", rc)),
                Err(e) => return mk(false, e),
            }
            // 切自定义风扇模式并校验（v6.1：不镜像 page 4 曲线表）
            if !protocol::write_wmi_mode(dchu, SUB_FAN_MODE, 6, 4, 5).unwrap_or(false) {
                let _ = protocol::write_wmi_mode(dchu, SUB_FAN_MODE, 0, 4, 5);
                return mk(false, "切换自定义风扇模式失败，已尝试交回 EC Auto（如未恢复请手动切回自动）".into());
            }
            // 等 EC 锁存运行时表：首次 450ms（v6.1 实测锁存时间），随后最多再重试 7 次 × 100ms。
            // T1/D1 由 EC 固定为 40°C/28%，帧里不携带，不能拿 frame[0] 比较。
            let mut ok = false;
            for attempt in 0..8 {
                std::thread::sleep(Duration::from_millis(if attempt == 0 { 450 } else { 100 }));
                let b13 = dchu.get_buffer(13, 256);
                if protocol::curve_readback_matches(&b13, &cmd.frame) {
                    ok = true;
                    break;
                }
            }
            if !ok {
                let _ = protocol::write_wmi_mode(dchu, SUB_FAN_MODE, 0, 4, 5);
                return mk(false, "曲线写回读回不一致，已尝试交回 EC Auto（如未恢复请手动切回自动）".into());
            }
            mk(true, format!("曲线「{}」写入并读回一致（节点2 {}°C/{}%，节点3 {}°C/{}%）",
                cmd.label, cmd.frame[2], (cmd.frame[3] as f64 * 100.0 / 255.0).round(),
                cmd.frame[4], (cmd.frame[5] as f64 * 100.0 / 255.0).round()))
        }
        WriteKind::Gpu => match protocol::stage_gpu_mode(dchu, cmd.mode) {
            Ok(()) => mk(true, format!("显卡模式「{}」已暂存，重启后生效（不会自动重启；在线读回不反映暂存值）", cmd.label)),
            Err(e) => mk(false, e),
        },
        WriteKind::Led => {
            if cmd.frame.len() % 7 != 0 || cmd.frame.is_empty() {
                return mk(false, "HID 帧必须为 7 字节整数倍".into());
            }
            let mut led = HidLed::new(dchu.guard.clone());
            for chunk in cmd.frame.chunks_exact(7) {
                let mut report = [0u8; 7];
                report.copy_from_slice(chunk);
                if let Err(e) = led.write_report(&report) { return mk(false, e); }
                std::thread::sleep(Duration::from_millis(1));
            }
            mk(true, format!("{} 已下发 {} 帧 HID（灯无软件读回，请肉眼核对）", cmd.label, cmd.frame.len() / 7))
        }
        WriteKind::LedMirror => {
            if cmd.frame.len() != 256 { return mk(false, "AppSettings 镜像必须 256 字节".into()); }
            // 等 HID 帧触发的 EC 异步镜像更新落定，再读-改-写，避免被覆盖
            std::thread::sleep(Duration::from_millis(200));
            // 读-改-写：保留 0x00..0x1F 与 0x50..0xFF，完整覆盖原厂灯效区 0x20..0x4F
            // （含全部模式状态字节 / Effect / Speed / Brightness / 颜色块）
            let mut page = dchu.read_app_settings(2, 0, 256);
            for i in 0x20usize..=0x4F { page[i] = cmd.frame[i]; }
            match dchu.write_app_settings(2, 0, &page) {
                Ok(_) => mk(true, format!("{} 已写入 AppSettings 镜像（灯无软件读回）", cmd.label)),
                Err(e) => mk(false, e),
            }
        }
        WriteKind::FlexiCharger => {
            let start = cmd.frame.first().copied().unwrap_or(0) as i32;
            let stop = cmd.frame.get(1).copied().unwrap_or(0) as i32;
            match protocol::set_flexi_charger(dchu, cmd.mode != 0, start, stop) {
                Ok(after) => mk(true, format!("充电窗口：{} {}%→{}%（EC 0x1E 读回一致）",
                    if after.enabled { "启用" } else { "不限制" }, after.start, after.stop)),
                Err(e) => mk(false, e),
            }
        }
        WriteKind::Keyboard => {
            if cmd.frame.len() < 3 { return mk(false, "键盘设置帧长度不足".into()); }
            let v = protocol::KeyboardSetting {
                fn_lock: cmd.frame[0] != 0,
                win_key: cmd.frame[1] != 0,
                win_fn_swap: cmd.frame[2] != 0,
            };
            match protocol::set_keyboard_setting(dchu, v) {
                Ok(after) => mk(true, format!("FnLock={} Win键={} Win/Fn交换={}（镜像读回一致）",
                    after.fn_lock, after.win_key, after.win_fn_swap)),
                Err(e) => mk(false, e),
            }
        }
        WriteKind::Touchpad => match os::set_touchpad_enabled(cmd.mode != 0) {
            Ok(v) => mk(true, format!("触控板：{}（注册表读回一致；是否响应请手指确认）", if v { "开" } else { "关" })),
            Err(e) => mk(false, e),
        },
        WriteKind::NumLock => {
            let (sent, cur) = os::toggle_numlock(cmd.mode != 0);
            mk(sent, format!("数字键盘 NumLock：已发送 {} 切换（读回 {}）",
                if cmd.mode != 0 { "开" } else { "关" }, if cur { "开" } else { "关" }))
        }
        WriteKind::Brightness => match os::set_screen_brightness(cmd.mode) {
            Ok(v) => mk(true, format!("屏幕亮度 {}%（WMI 读回 {}%）", cmd.mode, v)),
            Err(e) => mk(false, e),
        },
        WriteKind::Boost => {
            if cmd.mode == 1 {
                *saved_fan = dchu.read_app_settings(4, 5, 1).first().copied().unwrap_or(0) as i32;
                match protocol::write_wmi_mode(dchu, SUB_FAN_MODE, 1, 4, 5) {
                    Ok(true) => {
                        *boost.lock().unwrap() = true;
                        *deadline = Some(Instant::now() + Duration::from_secs(15));
                        mk(true, "一键强冷已开启（15s 看门狗，退出自动还原）".into())
                    }
                    Ok(false) => mk(false, "强冷风扇模式写回不一致".into()),
                    Err(e) => mk(false, e),
                }
            } else {
                let mode = if *saved_fan == 6 { 0 } else { *saved_fan };
                let restored = protocol::write_wmi_mode(dchu, SUB_FAN_MODE, mode, 4, 5);
                *boost.lock().unwrap() = false;
                *deadline = None;
                match restored {
                    Ok(true) => mk(true, "强冷已关闭，已还原原风扇模式".into()),
                    Ok(false) => mk(false, "强冷已关闭，但风扇模式读回不一致（请手动切回自动）".into()),
                    Err(e) => mk(false, format!("强冷已关闭，还原风扇模式失败：{}", e)),
                }
            }
        }
        WriteKind::Restore => {
            let r1 = protocol::write_wmi_mode(dchu, SUB_POWER_MODE, start_state.power_mode, 1, 1).unwrap_or(false);
            let r2 = protocol::write_wmi_mode(dchu, SUB_FAN_MODE, start_state.fan_mode, 4, 5).unwrap_or(false);
            *boost.lock().unwrap() = false;
            *deadline = None;
            mk(r1 && r2, format!("已恢复初始：电源={} 风扇={}（读回 {}）",
                start_state.power_mode, start_state.fan_mode, if r1 && r2 { "一致" } else { "部分不一致" }))
        }
        WriteKind::Diagnostic => match os::export_diag_pack(&dchu.guard.serial, &cmd.label) {
            Ok(p) => mk(true, format!("诊断包已导出（脱敏）：{}", p)),
            Err(e) => mk(false, e),
        },
        WriteKind::ExportConfig => {
            let dir = settings_dir();
            let _ = std::fs::create_dir_all(&dir);
            let p = dir.join("settings-export.json");
            let src = dir.join("settings.json");
            let settings = super::settings::Settings::load(&src);
            let canonical = match settings.to_canonical_string() {
                Ok(s) => s,
                Err(e) => return mk(false, format!("配置规范化失败：{}", e)),
            };
            let mut val: serde_json::Value = serde_json::from_str(&canonical).unwrap_or(serde_json::json!({}));
            if let Some(obj) = val.as_object_mut() {
                obj.insert("ExportVersion".into(), serde_json::json!(env!("CARGO_PKG_VERSION")));
                obj.insert("ExportedBy".into(), serde_json::json!("ClevoHelper Rust"));
            }
            let ok = std::fs::write(&p, serde_json::to_string_pretty(&val).unwrap_or_default()).is_ok();
            mk(ok, format!("配置已导出（v{}）：{}", env!("CARGO_PKG_VERSION"), p.display()))
        }
        WriteKind::ImportConfig => {
            let dir = settings_dir();
            let src = dir.join("settings-export.json");
            let dst = dir.join("settings.json");
            match std::fs::read(&src) {
                Ok(data) => match canonicalize_import(&data) {
                    Ok(canonical) => {
                        match atomic_write_config(&dst, &dir.join("settings.json.tmp"),
                            &dir.join("settings.json.bak"), &canonical) {
                            Ok(_) => mk(true, "配置已强类型校验并规范化导入（原配置已备份 .bak），重启面板后生效".into()),
                            Err(e) => mk(false, format!("写入配置失败：{}", e)),
                        }
                    }
                    Err(e) => mk(false, format!("导入失败：{}", e)),
                },
                Err(e) => mk(false, format!("读取导出文件失败：{}", e)),
            }
        }
        WriteKind::BatteryReport => mk(false, "电池报告命令应由专用路径处理".into()),
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // 进程退出兜底：强冷仍激活时先还原原风扇模式，再停队列线程
        if *self.boost_active.lock().unwrap() {
            let _ = self.tx.send(WriteCommand {
                kind: WriteKind::Restore, mode: 0, frame: Vec::new(), label: "exit-restore".into(),
            });
            std::thread::sleep(Duration::from_millis(150));
        }
        *self.stop.lock().unwrap() = true;
        if let Some(h) = self.handle.take() { let _ = h.join(); }
    }
}

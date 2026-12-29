//! 唯一串行写队列（std::sync::mpsc 单消费者）+ 读回校验 + 强冷 15s 看门狗。

use crossbeam_channel::{unbounded, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::dchu::Dchu;
use super::hid_led::HidLed;

#[derive(Debug, Clone)]
pub enum WriteKind { Power, Fan, Curve, Gpu, Led, Misc, Boost, Restore }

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
            loop {
                if *stop_c.lock().unwrap() { break; }
                // 15 秒强冷看门狗
                if boost_deadline.map(|d| Instant::now() >= d).unwrap_or(false) {
                    let _ = dchu_c.set_data(4, &[0x16, saved_fan_mode as u8]);
                    *boost_c.lock().unwrap() = false;
                    boost_deadline = None;
                    *last_c.lock().unwrap() = Some(LastWriteResult {
                        ok: false, message: "强冷 15s 超时，已还原原风扇模式".into(),
                        at: Instant::now(), kind: WriteKind::Boost,
                    });
                }
                let cmd = match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(c) => c,
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                    Err(_) => break,
                };
                let res = execute(&dchu_c, &cmd, &boost_c, &mut boost_deadline, &mut saved_fan_mode);
                *last_c.lock().unwrap() = Some(res);
            }
        });
        Self { tx, last_write, boost_active, handle: Some(handle), stop }
    }

    pub fn enqueue(&self, cmd: WriteCommand) -> Result<(), String> {
        self.tx.send(cmd).map_err(|e| e.to_string())
    }

    pub fn sender(&self) -> Sender<WriteCommand> { self.tx.clone() }
}

fn execute(
    dchu: &Dchu, cmd: &WriteCommand,
    boost: &Arc<Mutex<bool>>,
    deadline: &mut Option<Instant>,
    saved_fan: &mut i32,
) -> LastWriteResult {
    let at = Instant::now();
    let mk = |ok, message| LastWriteResult { ok, message, at, kind: cmd.kind.clone() };
    if let Err(e) = dchu.guard.ensure_write() { return mk(false, e); }

    match cmd.kind {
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
            let _ = dchu.set_data(4, &[0x16, 6]); // Custom
            std::thread::sleep(Duration::from_millis(450));
            let b13 = dchu.get_buffer(13, 256);
            let ok = b13.len() >= 21 && b13[16] == cmd.frame[16] && b13[18] == cmd.frame[18] && b13[20] == cmd.frame[20];
            if !ok {
                let _ = dchu.set_data(4, &[0x16, 0]); // 失败回 EC Auto
                return mk(false, "曲线写回读回不一致，已自动交回 EC Auto".into());
            }
            mk(true, format!("曲线「{}」写入并读回一致", cmd.label))
        }
        WriteKind::Gpu => {
            let frame = if cmd.frame.is_empty() { vec![0x15, cmd.mode as u8] } else { cmd.frame.clone() };
            match dchu.set_data_ex(4, &frame, &mut [0u8; 256]) {
                Ok(_) => mk(true, "显卡模式已暂存，重启后生效（不会自动重启）".into()),
                Err(e) => mk(false, e),
            }
        }
        WriteKind::Led => match HidLed::report_from_led_frame(&cmd.frame)
            .and_then(|report| HidLed::new(dchu.guard.clone()).write_report(&report))
        {
            Ok(()) => mk(true, format!("{} 已下发 HID 帧（灯无软件读回，请肉眼核对）", cmd.label)),
            Err(e) => mk(false, e),
        },
        WriteKind::Boost => {
            if cmd.mode == 1 {
                *saved_fan = dchu.get_buffer(13, 32).get(17).copied().unwrap_or(0) as i32;
                if let Err(e) = dchu.set_data(4, &[0x16, 1]) { return mk(false, e); }
                *boost.lock().unwrap() = true;
                *deadline = Some(Instant::now() + Duration::from_secs(15));
                mk(true, "强冷已开启（15s 看门狗）".into())
            } else {
                let mode = if *saved_fan == 6 { 0 } else { *saved_fan };
                let _ = dchu.set_data(4, &[0x16, mode as u8]);
                *boost.lock().unwrap() = false;
                *deadline = None;
                mk(true, "强冷已关闭，已还原原风扇模式".into())
            }
        }
        _ => match dchu.set_data(4, &[0x16, cmd.mode as u8]) {
            Ok(_) => mk(true, format!("{} → {}", cmd.label, cmd.mode)),
            Err(e) => mk(false, e),
        },
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // 进程退出/崩溃兜底：强冷激活时立刻还原原风扇模式
        if *self.boost_active.lock().unwrap() {
            let _ = self.tx.send(WriteCommand {
                kind: WriteKind::Restore, mode: 0, frame: Vec::new(), label: "exit-restore".into(),
            });
            std::thread::sleep(Duration::from_millis(120));
        }
        *self.stop.lock().unwrap() = true;
        if let Some(h) = self.handle.take() { let _ = h.join(); }
    }
}


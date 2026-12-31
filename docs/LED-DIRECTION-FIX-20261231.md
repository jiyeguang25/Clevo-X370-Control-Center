# ClevoHelper v2.2.3：灯效方向按钮修复

最终安装版本：6,449,152 字节，SHA-256 `1CD2B77BA2B07735DEF3AB4444F1E06134854D4904F972597D6131BDC891C083`
上一版备份：`C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper-v2.2.2-backup-20261231-184000.exe`（v2.2.2）

## 一、现象
灯效控制里的“方向 右/左/上/下”按钮点击后没有反应。

## 二、根因
1. `src/ui/rgb.rs` 方向按钮的点击处理只写了 `st.led_dir = i as i32;`，既没有记录日志，也没有通过串行写队列下发 HID 帧，更没有持久化到 `settings.json`。
2. 原厂协议里方向只对「波动」模式有效：`wave` 帧为 `CC 15 (0xA1 + dir) R G B 00`（单色），彩虹走固件调色板时为 `CC 15 (0x71 + dir) R G B 00`。Rust 界面在所有模式下都显示方向按钮，循环/静态等模式下即使下发也不会生效。
3. 顺带发现 `led_reports()` 用 `led_swatch < 0` 判断彩虹，导致 `-2`（自定义 HSV 纯色）也被当成彩虹、错误走 `0x71` 系列参数。

## 三、修复
- `rgb.rs`：
  - 仅当 `led_mode == 2`（波动）时显示方向按钮；其它模式显示提示“方向仅对「波动」模式生效”。
  - 点击方向后更新 `led_dir`、写日志，并立即入队 `WriteKind::Led` 下发 `st.led_reports()`。
- `main_state.rs`：
  - `led_reports()` 彩虹判定改为 `led_swatch == -1`，`-2` 自定义纯色正确走 `0xA1` 参数。
  - `apply_led_config` / `led_config` 读写 `dir` 字段。
- `settings.rs`：`LedConfig` 新增 `dir`（serde default 0，旧配置兼容）。
- `runtime.rs`：`led_sig` 纳入 `led_dir`，方向变化触发 settings.json 持久化；从 EC 镜像恢复配置时 `dir: 0`。
- 单测：
  - `led_wave_direction_changes_hid_parameter`：验证 4 个方向对应 `0xA1..0xA4`，彩虹对应 `0x71..0x74`。
  - `led_config_clamps_fields`：验证 `dir` 钳制到 0..3。

## 四、回归结果
- `cargo check --all-targets`：0 警告
- `cargo test`：**99 passed, 5 ignored**（5 项真机忽略测试此前全部通过：HID 枚举/写入、亮度往返、电池健康、电池报告生成）
- `--mock-stress-main`：**36/36 PASS**
- `--mock-stress`：**12/12 PASS**
- 最终安装 exe 与 `dist\ClevoHelper.exe`、`target\release\clevohelper.exe` 三处 SHA-256 一致。

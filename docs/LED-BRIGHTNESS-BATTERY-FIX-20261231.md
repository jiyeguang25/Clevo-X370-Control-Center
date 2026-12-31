# ClevoHelper v2.2.2：灯效注入、亮度滑杆、电池健康与电池报告修复

最终安装版本：6,448,128 字节，SHA-256 `DB0873F6C85634ED68A77A25993E248CB2EFB5B334397DB6A40D3150F257EBE8`
上一版备份：`C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper-v2.2.1-backup-20261231-183000.exe`（v2.2.1）

## 一、灯效注入失败

### 根因
`src/core/hid_led.rs` 中 `HidP_GetCaps` 的返回码判断错误：

- Windows 的 `HIDP_STATUS_SUCCESS = 0x00110000`（1114112），不是 0；
- 提交 `75f5afe`（iter81-90 “HID 安全加固”）把原来的 `>= 0` 改成了 `== 0`；
- 结果 4 个 `048D:8910` HID 集合全部被判为不匹配，`find_device_path()` 永远返回 `None`，所有灯效写入报“未找到 048D:8910 / 0xFF89:0xCC 键盘灯命令集合”。

实测枚举结果（修复前）：

| 集合 | UsagePage | Usage | Feature 长度 |
|---|---|---|---|
| COL01 | 0xFF89 | 0x10 | 17 |
| **COL02** | **0xFF89** | **0xCC** | **7** |
| COL03 | 0xFF89 | 0xCE | 3 |
| COL04 | 0xFF89 | 0xCF | 65 |

### 修复
- `hid_led.rs`：新增 `HIDP_STATUS_SUCCESS = 0x0011_0000`，用 `caps_are_led_command(status, usage_page, usage)` 正确判定；单测覆盖 0x00110000 成功、0 失败以及 Usage 过滤。
- 真机忽略测试：`real_device_command_collection_is_found`、`real_device_accepts_feature_report` 均通过（发送当前亮度/速度帧 `[0xCC,0x09,10,5,0,0,0]`，不改变视觉效果）。
- `worker.rs`：HID 帧与 AppSettings 镜像分两条命令入队，镜像成功不再掩盖前一条 HID 失败；失败会合并成 `ok=false` 并进入底栏“写入失败”，避免误报“灯效已下发”。

## 二、仪表盘亮度无法调节

### 根因
硬件亮度链路本身正常（WMI 实测 72% → 70% → 72% 可写可读回；dxva2 在该机返回不支持，自动回退 WMI）。问题在 UI 状态：

- `RuntimeApp::update()` 每帧先执行 `st.sync_from_snapshot(&snap)`；
- `sync_from_snapshot()` 无条件执行 `self.brightness = snap.brightness...`；
- 拖动时刚设置的 `st.brightness` 被秒级旧快照覆盖回原值，松手时 `drag_stopped()` 把旧值重新入队，所以看起来“调不动”。

### 修复
- `MainState` 新增 `bright_edit_at: Option<Instant>`；拖动/写入后 5 秒内不被旧快照回填，写入失败时在 `runtime.rs` 立即清除并回填真实值。
- `dash.rs` 滑杆改为 `Sense::click_and_drag()`：支持点击直接设值、拖动实时预览、松手写入并读回校验。
- 单测 `brightness_edit_is_not_overwritten_by_stale_snapshot` 通过；真机忽略测试 `real_screen_brightness_write_roundtrips` 通过（写入并还原 72%）。

## 三、电池健康不可见与电池报告入口缺失

### 电池健康
`telemetry.rs` 原来只在采样线程启动时调用一次 `os::battery_health()`；如果首次 WMI 查询失败或返回 0，会一直使用 `(0, 0)`，UI 永久显示“健康度 -- / 容量 -- Wh”。

修复：健康度缺失或为 0 时每 30 秒重试，拿到真实值后固定使用；`real_battery_health_reads_nonzero` 真机测试通过（本机健康度约 87%，满充容量约 89.4 Wh）。电池与系统页继续显示“健康度 / 当前容量 / 剩余续航”。

### 电池报告
Rust 版 UI 重构时遗漏了旧版 PowerShell 的电池报告入口。本版恢复：

- `src/core/os.rs` 新增 `battery_report_path()`、`generate_battery_report_file()`、`generate_battery_report()`、`open_battery_report()`；
- 调用 `powercfg.exe /batteryreport /output %LOCALAPPDATA%\ClevoHelper\artifacts\battery-report.html`（`CREATE_NO_WINDOW`），生成后用 `ShellExecuteW("open")` 交给系统默认程序打开；
- `WriteKind::BatteryReport` 由写队列执行（不经过硬件机型守卫，不写 EC/HID）；
- 电池与系统页左下新增“生成电池报告”“打开报告”按钮及保存路径提示；
- 真机忽略测试 `real_battery_report_generates_html` 通过：生成 51,720 字节合法 HTML。

## 四、回归结果

- `cargo check --all-targets`：0 警告
- `cargo test`：**98 passed, 5 ignored**（5 个真机忽略测试单独执行全部通过：HID 枚举/写入、亮度往返、电池健康、电池报告生成）
- `--mock-stress-main`：**36/36 PASS**
- `--mock-stress`：**12/12 PASS**
- 最终安装 exe 与 `dist\ClevoHelper.exe`、`target\release\clevohelper.exe` 三处 SHA-256 一致。

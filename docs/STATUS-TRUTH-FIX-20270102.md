# ClevoHelper v2.2.6：状态显示与事实对齐（GPU / EC 电源风扇 / 设备开关）

最终安装版本：6,452,224 字节，SHA-256 `0D4A3D798873707ECCEDB026CA016E9445EF791EA70E36E14319C46712906089`
上一版备份：`C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper-v2.2.5-backup-20270102-123500.exe`（v2.2.5）

## 一、GPU 模式错显示“动态”

### 根因
- 实机 DCHU 读回：`res[0]=2`（dGPU 独显），`mask=0x0B`（支持核显/独显/动态）。
- `telemetry.rs` 已把原生模式归一化为 `0=核显 / 1=独显 / 2=动态`；
- `main_state.rs::sync_from_snapshot()` 又对已归一化的值做了一次映射 `1 => 2`，导致独显被显示成“动态”。

### 修复
- 去掉二次映射，`self.gpu_mode = snap.gpu_mode`。
- 原生模式完整归一化：`1→0 核显`、`2→1 独显`、`3→3 混合`、`4→2 动态`、其它 `→ -1 未知（读取失败）`。
- 新增 `gpu_staged: Option<i32>`，把“当前生效（硬件读回）”和“本会话暂存的 pre-boot 选择”彻底分开：
  - 当前行：`当前生效：dGPU 独显（硬件读回）`；
  - 暂存行：`未暂存切换` 或 `已暂存：动态（重启后生效；当前仍是 独显）`；
  - 按钮高亮只反映暂存选择，不再覆盖当前生效状态；托盘显卡菜单也改为只写 `gpu_staged`。
- 单元测试 `gpu_sync_keeps_active_dgpu_and_pending_stage_separate` 通过。

## 二、性能监控小窗的“电源 均衡 / 风扇 自动”

- 这两个不是残留设置，而是每 1 秒从 EC AppSettings 读回的实时状态：
  - `power_mode` 来自 page1[1]（当前 3=均衡，Windows 电源计划也确为“平衡”）；
  - `fan_mode` 来自 page4[5]（当前 0=自动；保存的自定义曲线未 Apply 到 EC，所以 EC 仍是 Auto）。
- 为避免误解，小窗状态行改为 `EC电源 均衡 · EC风扇 自动 · 电量 xx%`，明确表示 EC 实时读回而非设置项；底部四个电源按钮是电源档位快切，仍保留。
- 单元测试更新为断言 `EC电源` / `EC风扇`。

## 三、数字键盘等设备状态

- 触控板、Win 键、FnLock、Win/Fn 交换、数字键盘本就每帧从 `TelemetrySnapshot` 同步（注册表 / OS / EC page1 实时读回）。
- 修复点击后被上一帧旧快照弹回的问题：新增 `dev_edit_at`，点击后 3 秒内保留目标态，等待写入与下一次快照；写入失败在 `runtime.rs` 立即清除保持并回填真实读回值。
- 设备面板标题右侧新增“状态自动读回”提示。
- 本机实测快照：`numlock_on=True` 与 Windows `GetKeyState(VK_NUMLOCK)=True` 一致；`touchpad_on=True` 与注册表 `Enabled=1` 一致；`fn_lock=False / win_key=True / win_fn_swap=False` 来自 EC page1。
- 新增单测 `device_toggle_edit_holds_until_write_settles`。

## 四、回归结果

- `cargo check --all-targets`：0 警告
- `cargo test`：**103 passed, 6 ignored**
- `--mock-stress-main`：**36/36 PASS**；`--mock-stress`：**12/12 PASS**
- 最终安装 exe 与 `dist\ClevoHelper.exe`、`target\release\clevohelper.exe` 三处 SHA-256 一致。

# ClevoHelper v2.2.7：性能释放/电源切换“写入失败”与电源计划修复

最终安装版本：6,454,272 字节，SHA-256 `35255BF4A39D99CDAA62D5FD878626BF12C9EEE2EDA9BC97B80711190A1E9F95`
上一版备份：`C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper-v2.2.6-backup-20270102-124500.exe`（v2.2.6）

## 一、问题定位

1. **小窗电源按钮没有接线**：`mini.rs` 的 `power_pills()` 只负责绘制，没有 `interact/clicked`，点击“省电/安静/均衡/性能”不会触发任何写入，也不会更新状态。
2. **电源计划别名语义反了**：`os.rs::set_power_plan` 使用 `SCHEME_MIN/SCHEME_MAX`。本机实测 `SCHEME_MIN` 切到高性能、`SCHEME_MAX` 切到节能，导致“省电/性能”档同步的 Windows 计划正好相反。
3. **写入读回过于脆弱**：`protocol::write_wmi_mode` 不检查 `SetDCHU_Data` 返回码，且写完只立即读回一次；采样线程与写线程共用 DCHU 缓冲/EC 镜像异步落定时，可能瞬时读到旧值，误报“写入失败”。
4. **错误被掩盖**：点击性能档会连续入队 `Power` + `PowerPlan`；若 EC 电源写入失败而 Windows 电源计划切换成功，最终 `last_write` 会显示成功，掩盖真实失败。
5. **托盘电源菜单**：日志档位名称映射错误（1/2/3 顺序错），且只写 EC 电源模式、不同步 Windows 电源计划。

## 二、修复

- `mini.rs`：`MiniUiOutcome` 新增 `power_clicked: Option<i32>`；四个电源按钮改为可点击并带 Tooltip；`runtime.rs` 小窗回调收到点击后更新主状态并入队 `Power` + `PowerPlan`。
- `os.rs`：`set_power_plan` 改用明确 GUID：
  - 0 节能 = `a1841308-3541-4fab-bc81-f71556f20b4a`
  - 1 平衡 = `381b4222-f694-41f0-9685-ff5bb260df2e`
  - 2 高性能 = `8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c`
- `protocol.rs::write_wmi_mode`：
  - 检查 `SetDCHU_Data` 返回码必须为 121，否则返回明确错误；
  - 写入 AppSettings 镜像后最多重试读回 8 次 × 25ms，避免一次瞬时旧值误报。
- `worker.rs`：记录 `power_error`，若 `Power` 失败随后 `PowerPlan` 成功，会把 EC 写入失败合并进最终结果并标 `ok=false`，不再被掩盖。
- `runtime.rs`：托盘电源动作修正档位名称映射，并同时入队 `PowerPlan` 同步 Windows 电源计划。

## 三、真机验证

- `real_power_mode_write_diagnostic`：EC 原始值 3 → 写入 2（`set_data rc=121`，`write_app rc=1`，读回 `[2]`）→ 还原 3 成功；写同值 3 也成功。
- `real_power_sequence_diagnostic`：按 UI 顺序执行 `Power + PowerPlan`，最终结果 `ok=true`；还原后 EC 回到 3。
- `real_power_plan_guids_map_correctly`：plan 0→节能 GUID、plan 2→高性能 GUID、plan 1→平衡 GUID 全部断言通过；测试结束恢复平衡。
- `cargo test`：**103 passed, 9 ignored**；`cargo check --all-targets`：0 警告
- `--mock-stress-main`：**36/36 PASS**；`--mock-stress`：**12/12 PASS**
- 最终安装 exe 与 `dist\ClevoHelper.exe`、`target\release\clevohelper.exe` 三处 SHA-256 一致。

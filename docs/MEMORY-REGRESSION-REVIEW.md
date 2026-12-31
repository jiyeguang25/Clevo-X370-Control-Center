# 启动内存暴涨根因与修复记录（v2.2）

日期：2026-12-31  
最终安装版本：6,358,016 字节，SHA-256 `DE71C820D63867A8023E85F62DCAF32900777D021E4D4EE529C0727116DE6E1B`

## 一、根因（已实测确认）

根因是 `src/core/os.rs` 中 dxva2 的 FFI 声明写错：

```rust
// 错误声明：第二个参数实际是 DWORD 数组长度，不是 *mut u32
fn GetPhysicalMonitorsFromHMONITOR(
    h_monitor: *mut c_void,
    count: *mut u32,
    arr: *mut PhysicalMonitor,
) -> i32;
```

调用时传了 `&mut count`，于是 API 把“计数变量的地址”当成了“数组长度”。在这个构建的栈地址下，这个长度是一个极大的值，`GetPhysicalMonitorsFromHMONITOR` 内部因此发生约 38–55 GB 的分配，进程在 1–2 秒内提交内存暴涨，随后拖垮显存/桌面并崩溃。

正确用法是先调用 `GetNumberOfPhysicalMonitorsFromHMONITOR` 取得数量，再把数量**按值**传给 `GetPhysicalMonitorsFromHMONITOR`：

```rust
fn GetNumberOfPhysicalMonitorsFromHMONITOR(h_monitor: *mut c_void, count: *mut u32) -> i32;
fn GetPhysicalMonitorsFromHMONITOR(h_monitor: *mut c_void, count: u32, arr: *mut PhysicalMonitor) -> i32;
```

修复后的 `with_first_monitor` 会先取数量、做 `count <= 64` 的防御性上限、按数量分配数组，再按值传入 `count`。

> 说明：之前把问题归因于 NVIDIA OpenGL 线程优化 / `egui_glow` 缓冲上传，这个判断是**错误**的。相关规避（`__GL_THREADED_OPTIMIZATIONS=0`）保留为降低 CPU 的防御性优化，但它不是本次内存暴涨的根因。

## 二、隔离证据

| 测试方式 | 是否运行真实采样 | 结果 |
| --- | --- | --- |
| `--tray`（主窗隐藏、小窗关闭） | 否（采样门控暂停） | 12 秒稳定在约 111 MB 工作集 / 114 MB 私有内存，CPU 不增长 |
| `--mini-only --mock-stress-live` | 否（只写固定压力快照） | 12 秒稳定在约 115 MB 工作集 / 108 MB 私有内存 |
| `--mini-only` | 是 | 2 秒内私有内存涨到约 63.7 GB |
| `--dump-snapshot`（一次性采样） | 是 | 0.9 秒内私有内存涨到约 39–42 GB |
| 在 `--dump-snapshot` 中分步记录 | 是 | PDH / NVML / 电池健康 / `sample_real` 各步都在 27 MB 左右；调用 `screen_brightness()` 后暴涨 |
| 在 `screen_brightness()` 内继续分步 | 是 | `MonitorFromPoint` 后正常；进入 `GetPhysicalMonitorsFromHMONITOR` 后内存直接跳到 38 GB |

也就是说，问题不在 UI、字体、OpenGL、NVML、PDH、DCHU，也不在 PowerShell 回退，而在 dxva2 枚举物理显示器这一步。

## 三、修复后实测

修复版覆盖安装后，在未做硬件写入的情况下做了短时受控观察：

| 场景 | 观察时长 | 工作集 | 私有内存 | 专用显存 | 结果 |
| --- | --- | --- | --- | --- | --- |
| `--dump-snapshot` 一次性采样 | 约 1.2 秒后正常退出 | 约 38.5 MB | 约 27.3 MB | — | 正常输出真实 CPU/GPU 遥测 |
| `--mini-only` 小窗 | 16 秒 | 138–147 MB | 130–139 MB | 9.5 MB | 平稳，无增长 |
| 正常启动主面板 | 16 秒 | 146–150 MB | 151–155 MB | 25.5 MB | 平稳，无增长 |
| 主面板最小化（小窗未开） | 10 秒 | 149.5 MB | 140.5 MB | — | 内存不变；CPU 累计时间 8.00 → 8.05 秒，采样已暂停 |

结论：修复版不再出现几十 GB 的启动分配，内存保持在一百多 MB 量级。

## 四、其他保留的修改

1. **按页面可见性暂停采样（SamplingGate）**
   - 主面板隐藏/最小化且小窗关闭/被“仅全屏”隐藏时，采样线程阻塞在 Condvar，不访问 DCHU、PDH、NVML、`nvidia-smi` 或亮度接口。
   - 恢复可见时重新采样；隐藏时释放 PDH 查询并调用 NVML 关闭流程。
   - `--tray`、`--mini-only`、`--smoke` 都按真实可见状态初始化。
2. **隐藏时停止绘制**
   - 主面板不可见/最小化时不执行 `paint_main`；小窗不可见时不克隆快照、不绘制。
   - 无页面时保留 500 ms 托盘轮询，保证托盘菜单仍能唤出主面板/小窗。
3. **减少每帧冗余**
   - 运行时审计关闭（`Audit::runtime`），不再每帧重复文本排版和矩形登记。
   - 调色板只在主题变化时应用；小窗的 builder/可见性/样式状态跨帧保存。
4. **子进程并发修复**
   - 全局 `spawn_locked` 串行化所有 `Command::output()`，避免 Rust std `child_pipe::AsyncPipe::schedule_read` 并发断言（22:34/22:50 的 `0xc0000409`）。

## 五、关于今天早上的启动

今天早上开机时，启动快捷方式指向的 `%LOCALAPPDATA%\ClevoHelper\ClevoHelper.exe` 仍是 12 月 30 日 23:53 安装的中间构建（SHA-256 `FC334457...`），它仍带着错误的 dxva2 声明，因此会继续暴涨。真正修正 dxva2 的构建（`DE71C820...`）在 12 月 31 日 00:01 才编译完成，并在 12:25 才覆盖安装。早上那次启动没有用上修正版。

启动快捷方式已确认指向：

```
Target = C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper.exe
Args   = ''
```

当前安装文件、`dist\ClevoHelper.exe` 和 `target\release\clevohelper.exe` 均为修正版 `DE71C820...`。

## 六、备份

- 旧 v2.2（12/30 22:59，问题版本）：`ClevoHelper-v2.2-prefix-backup-20261230-235320.exe`
- 中间错误构建（12/30 23:53，dxva2 未修正）：`ClevoHelper-v2.2-dxva2-prefix-backup-20261231-122500.exe`
- 更早的 v2.1 / v2.0 / v1.5 备份保持不变。

## 七、后续

- 当前修正版已通过 `cargo check --all-targets`（0 警告）和 `cargo test`（85 项全绿）。
- 启动快捷方式无需修改，下次开机/登录会直接使用修正版。
- 测试进程已结束；没有留下运行中的 ClevoHelper。

# ClevoHelper v2.2.1：主面板收进托盘后托盘菜单失效的修复

最终安装版本：6,443,008 字节，SHA-256 `1803A3DF1CB51114564E088418F09A1B004BD6AC02F78C47BDCB760CFCBEC287`
上一版备份：`C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper-v2.2-trayfix-backup-20261231-170431.exe`（`7330DCD1…BBA2C`，即 v2.2）

## 一、现象

主面板点击关闭按钮“收进托盘”后：

- 右键托盘图标能正常弹出菜单；
- 但点击“显示主面板”没有反应，面板无法恢复；
- 同一状态下“性能监控小窗”以及电源模式、风扇最大、显卡模式、退出等托盘菜单动作也不会被执行。

## 二、根因

1. 主窗口收进托盘时，`RuntimeApp::update()` 通过 `ViewportCommand::Visible(false)` 调用 winit 的 `ShowWindow(SW_HIDE)`。
2. Windows 对不可见窗口不会投递普通重绘消息。实测 `RedrawWindow(hwnd, NULL, 0, RDW_INTERNALPAINT)`：隐藏窗口收到 `WM_PAINT` 次数为 **0**，显示窗口为 **1**。
3. eframe/winit 只有在收到 `WM_PAINT` 后才会派发 `RedrawRequested`，进而调用 `RuntimeApp::update()`。
4. 原实现把 `TrayHost::poll()`（读取 `tray-icon` / `muda` 的全局事件通道）放在 `RuntimeApp::update()` 中。主窗口隐藏后 `update()` 停摆，菜单事件虽然已经被 `muda` 写入通道，但永远没人消费，所以菜单能弹出却点不动。
5. 实机复现：对 `tray_icon_app` 窗口发送 `WM_COMMAND 1002`（等价点击“显示主面板”）后等待 2 秒，主窗口仍为 `vis=False`；隐藏期间进程 CPU 增量约 0，说明主循环确实停了。

## 三、修复

### 1. `src/platform/tray.rs`：托盘事件独立监听线程

- 新增 `clevo-tray-pump` 后台线程，使用 `crossbeam_channel::select!` 同时等待 `TrayIconEvent::receiver()` 与 `MenuEvent::receiver()`。
- 托盘事件映射为 `TrayAction` 后写入 `TrayHost` 的 `action_rx` 队列；`TrayHost::poll()` 改为只排空该队列。
- 收到可识别动作后调用 `crate::platform::win32::wake_main_window()`，主动让隐藏的主循环跑一帧 `update()`。
- `Drop` 时置停止标志并 join，避免线程泄漏。
- 新增单测：左键单击/双击映射 `ShowMini`，右键与按下事件忽略；菜单 ID 映射继续保留。

### 2. `src/platform/win32.rs`：唤醒隐藏主窗口

```rust
pub fn wake_main_window() {
    if let Some(hwnd) = find_by_title("ClevoHelper") {
        unsafe { let _ = PostMessageW(hwnd, WM_PAINT, 0, 0); }
    }
}
```

直接投递一条 `WM_PAINT` 给隐藏的 eframe 主窗口，winit 的 `WM_PAINT` 处理器会派发 `RedrawRequested`，eframe 调用 `RuntimeApp::update()`。随后：

- `ShowMain`：走原有 `Visible(true)` / `Minimized(false)` / `Focus` 命令，由 winit 正常恢复显示；
- `ShowMini`：走原有延迟小窗视口创建流程；
- `Power` / `FanCycle` / `Gpu` / `RepairDriver` / `Exit`：全部由原有 `handle_action` 处理，不改硬件协议与写队列。

不修改 `core/dchu.rs`、`protocol.rs`、`worker.rs`、`guard.rs`、`telemetry.rs`，不引入 WebView2，仍为单文件 exe。

### 3. `src/ui/runtime.rs`：隐藏时停止根视口周期重绘

排查隐藏启动时还发现一个旧版 v2.2 就存在的忙等问题：主窗隐藏后仍对根视口调用 `request_repaint_after()`，而隐藏 HWND 的 `request_redraw()` 收不到 `WM_PAINT`，winit/eframe 会停在 `ControlFlow::Poll` 空转，`--tray` 启动时实测占满约 1 个逻辑核。现在仅当 `main_now_visible` 为真时才给根视口预约重绘；小窗有独立视口自行驱动，主窗隐藏时由托盘事件线程按需唤醒。隐藏稳定后 CPU 增量由约 1.0 秒/秒降为 **0 秒/4 秒**。

## 四、验证

- 构建：`cargo check --all-targets` 通过；`cargo test` **95 passed**；`--mock-stress-main` **36/36**、`--mock-stress` **12/12** 通过。
- 真机隐藏启动（`--tray`）后：
  - 发送托盘菜单命令 `WM_COMMAND 1002`（显示主面板）→ 2 秒内主窗口从 `vis=False` 变为 `vis=True`，截图确认正常绘制；
  - 发送托盘菜单命令 `WM_COMMAND 1001`（性能监控小窗）→ 小窗变为 `vis=True`，主窗口保持隐藏；
- 隐藏状态稳定后 CPU 增量 **0 秒 / 4 秒**（修复了旧版 `--tray` 隐藏忙等约 100% 单核的问题），未引入忙等。
- 最终安装 exe：`%LOCALAPPDATA%\ClevoHelper\ClevoHelper.exe`、`dist\ClevoHelper.exe`、`target\release\clevohelper.exe` 三处 SHA-256 一致。

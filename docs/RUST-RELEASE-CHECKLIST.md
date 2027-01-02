# ClevoHelper v2.2.8（Rust）发布与验收清单

> 目标机型：`COLORFUL X17 Pro Max`（Clevo X370SN）；单文件原生 EXE；无 WebView2 / Electron / Tauri；无 OSD；无第三方黑名单内核驱动。
> 工具链：`stable-x86_64-pc-windows-gnu` + `C:\msys64\mingw64\bin`（本机无 MSVC `link.exe`）。

## 1. 发布产物
| 文件 | 大小 | SHA-256 | 用途 |
|---|---|---|---|
| `dist\ClevoHelper.exe` | 6,452,736 B | `571EAF198AF7090EFACF1901250BCB73E97A429290C51FA6662E378C7FE1810F` | **v2.2.8 单文件原生 EXE**（内嵌原厂 `InsydeDCHU.dll`、应用图标与头像，首次运行释放到 `%LOCALAPPDATA%\ClevoHelper\lib`；5–15 MB 目标内） |
| `dist\ClevoHelper-v1.5-backup.exe` | 9,969,664 B | `53AD6D6310A2CA8661BE2151C6CADA11095EDB6FCDDE18A23FB089B3E2EA7ADF` | **应急回滚**：PowerShell v1.5（内部代号 v6.1） |
| `dist\SHA256SUMS.txt` | — | — | 上述两文件校验和 |

## 2. 分层与核心约束
- `src/core/`：`guard`（SMBIOS Type 1 + WMI 回退读 `X370SN` 序列号；`--force-write` / `CLEVOHELPER_FORCE_WRITE=1` 逃生门）、`dchu`（libloading 动态加载 + 统一守卫拦截）、`protocol`（block 12/13 解码、block 14 含斜率曲线帧、WMI 121 模式写入+镜像读回、cmd4 0x15/0x16 显卡、0x1E/0x1F FlexiCharger、0x19 键盘设置）、`hid_led`（SetupAPI 枚举 `048D:8910` + `UsagePage 0xFF89 / Usage 0xCC` 命令集合 + 7 字节 feature report）、`pdh`/`nvml`/`os`（CPU PDH 有效频率/利用率/RAPL 功耗、NVML GPU 时钟/功耗/利用率、Win32 电池/RAM/NumLock/触控板注册表、WMI 亮度/电池健康、脱敏诊断包）、`telemetry`（不可变 `TelemetrySnapshot` + 1s 采样线程 + 主窗/小窗共享 `Arc<Mutex<...>>`）、`smoother`（EMA + 死区 1°C/1W/30RPM）、`worker`（crossbeam-channel 单消费者串行写队列 + 各类真实写入与读回校验 + 曲线失败回 EC Auto + 全零帧防呆 + 15s 强冷看门狗 + 进程退出兜底还原）、`settings`（serde 默认值补全）、`watcher`（声明式规则，默认关闭，30s 冷却）。
- `src/ui/`：`eframe/egui` 自绘（glow 后端，系统 `msyh.ttc` 中文字体 + Consolas 等宽数字），主窗口 980×640 三页签（真 4 节点风扇曲线 / 真 HSV 取色盘 / 双泳道充电窗口 / 8 开关 + 外观深/浅选择 + 5 设备开关）、托盘小窗横排 520×176 / 竖排 300×320（三行紧凑卡片、幽灵按钮、透明度与仅全屏隐藏）、深浅主题。
- `src/platform/`：`SingleInstance` 单实例互斥、`tray-icon` 托盘菜单（独立 `clevo-tray-pump` 线程阻塞接收 tray/menu 事件并唤醒隐藏主循环；左键/双击开小窗；右键电源/风扇最大/显卡/主面板/修复驱动/退出，勾选态同步，悬停动态温度）、`WH_KEYBOARD_LL` 全局热键（默认关闭，退出必卸载，`Ctrl+Alt+1~4` 切电源、`5` 切风扇，250ms 防连发，无 OSD）。
- **灯控防熄灭（对齐 GitHub v1.1）**：灯控芯片断电/S3 唤醒即失忆，EC AppSettings page2 镜像仍在；启动时按 `settings.json → EC 镜像（彩虹判据：支持彩虹且 RGB=0/0/0 → 固件调色板而非纯黑）` 注入真实 HID 帧 + 完整 page2 镜像（0x20..0x4F）；采样停摆 ≥45s 判定睡眠唤醒并自动重注入；灯效页提供「重新注入灯效」手动按钮；每次改灯自动持久化 `settings.json` 的 `led` 段。
- `src/main.rs`：PerMonitorV2 DPI、内嵌 DLL 释放、CLI 与 `--mock-stress` 极值验证。

## 3. 回归命令与通过标准
```powershell
$root = 'C:\Users\yeguang\DSH\ClevoHelper'
$env:PATH = 'C:\msys64\mingw64\bin;' + $env:PATH
cargo build --release --manifest-path "$root\Cargo.toml"
powershell -File "$root\tools\phase1-rust-verify.ps1"   # 守卫 + B13/APP2 与 PowerShell 逐字节一致
powershell -File "$root\tools\phase2-rust-verify.ps1"   # 小窗 12 组极值截图与几何审计
powershell -File "$root\tools\phase3-rust-verify.ps1"   # 主窗口 36 组极值截图与几何审计（含 90°/60% + 现在 94°C）
& "$root\dist\ClevoHelper.exe" --smoke                   # PHASE4 SMOKE PASS
& "$root\dist\ClevoHelper.exe" --dump-snapshot          # 真机遥测 JSON（CPU/GPU/风扇/充电/亮度）
powershell -File "$root\tools\functional-rust-verify.ps1" # 真机逐项写入+读回+还原
powershell -File "$root\tools\publish-rust.ps1"         # 发布 + SHA-256 + 回归
```
通过标准：Phase 1 `B13/APP2 byte-equal = True`；Phase 2 12 组 + Phase 3 36 组截图 **0 重叠 / 0 横向裁切 / 0 文本溢出**；`cargo test` 全绿；`--functional-test --apply` 电源/风扇/曲线/充电窗口/键盘镜像/触控板/显卡暂存/亮度/HID 灯全部 `PASS` 并还原初始状态（NumLock 在无交互桌面会话下仅 `WARN` Win32 err=5，交互式登录下可用）；`--smoke` 退出码 0；单实例第二次启动提示「已在运行」。

## 4. 回滚
将 `dist\ClevoHelper-v1.5-backup.exe` 复制为 `dist\ClevoHelper.exe` 即回到公开 v1.5（PowerShell v6.1）（SHA-256 见上表）。

## 5. 百轮修正专项状态
- 源码与 `target\release\clevohelper.exe` 为 **v2.2.8**（190+ 轮迭代 + 缺陷收敛 + UI 精修 + 托盘/灯效/亮度/电池/方向/取色/自启窗口/状态对齐 + 电源切换修复 + 风扇曲线读回校验修复），`cargo test` 104 项全绿（10 项真机忽略测试单独执行全过）、`cargo check --all-targets` 零警告、`--mock-stress` 12 例 + `--mock-stress-main` 36 例极值审计全绿。
- 已安装运行的 `dist\ClevoHelper.exe` / `%LOCALAPPDATA%\ClevoHelper\ClevoHelper.exe` 已更新为 **v2.2.8**（SHA-256 `571EAF19…FE1810F`）。
- 发布前请重新计算 `dist\ClevoHelper.exe` 的 SHA-256 并更新第 1 节表格与 `dist\SHA256SUMS.txt`。

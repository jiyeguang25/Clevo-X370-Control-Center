# ClevoHelper v7.0 Rust 发布与验收清单

> 目标机型：`COLORFUL X17 Pro Max`（Clevo X370SN）；单文件原生 EXE；无 WebView2 / Electron / Tauri；无 OSD；无第三方黑名单内核驱动。
> 工具链：`stable-x86_64-pc-windows-gnu` + `C:\msys64\mingw64\bin`（本机无 MSVC `link.exe`）。

## 1. 发布产物
| 文件 | 大小 | SHA-256 | 用途 |
|---|---|---|---|
| `dist\ClevoHelper.exe` | 5,803,520 B | `E39A9AFF3D73D7EF1C46FDE231D6AD53A4F6EC05B7F2D596124F45A3817214DE` | **单文件原生 EXE**（内嵌原厂 `InsydeDCHU.dll`，首次运行释放到 `%LOCALAPPDATA%\ClevoHelper\lib`；5–15 MB 目标内） |
| `dist\ClevoHelper-v6.1-backup.exe` | 9,969,664 B | `53AD6D6310A2CA8661BE2151C6CADA11095EDB6FCDDE18A23FB089B3E2EA7ADF` | **应急回滚**：PowerShell v6.1 |
| `dist\SHA256SUMS.txt` | — | — | 上述两文件校验和 |

## 2. 分层与核心约束
- `src/core/`：`guard`（SMBIOS Type 1 + WMI 回退读 `X370SN` 序列号；`--force-write` / `CLEVOHELPER_FORCE_WRITE=1` 逃生门）、`dchu`（libloading 动态加载 + 统一守卫拦截）、`hid_led`（SetupAPI 枚举 `048D:8910` + 7 字节 feature report）、`telemetry`（不可变 `TelemetrySnapshot` + 1s 采样线程 + 主窗/小窗共享 `Arc<Mutex<...>>`）、`smoother`（EMA + 死区 1°C/1W/30RPM）、`worker`（crossbeam-channel 单消费者串行写队列 + block 13 读回校验 + 失败回 EC Auto + 全零帧防呆 + 15s 强冷看门狗 + 进程退出兜底还原）、`settings`（serde 默认值补全）、`watcher`（声明式规则，默认关闭，30s 冷却）。
- `src/ui/`：`eframe/egui` 自绘（glow 后端，系统 `msyh.ttc` 中文字体 + Consolas 等宽数字），主窗口 980×640 三页签（真 4 节点风扇曲线 / 真 HSV 取色盘 / 双泳道充电窗口 / 9+5 ToggleSwitch）、托盘小窗横排 520×176 / 竖排 300×290（两行顶栏、透明度与仅全屏隐藏）、深浅主题。
- `src/platform/`：`SingleInstance` 单实例互斥、`tray-icon` 托盘菜单（双击开小窗；右键电源/显卡/主面板/修复驱动/退出）、`WH_KEYBOARD_LL` 全局热键（默认关闭，退出必卸载，无 OSD）。
- `src/main.rs`：PerMonitorV2 DPI、内嵌 DLL 释放、CLI 与 `--mock-stress` 极值验证。

## 3. 回归命令与通过标准
```powershell
$root = 'C:\Users\yeguang\DSH\ClevoHelper'
$env:PATH = 'C:\msys64\mingw64\bin;' + $env:PATH
cargo build --release --manifest-path "$root\Cargo.toml"
powershell -File "$root\tools\phase1-rust-verify.ps1"   # 守卫 + B13/APP2 与 PowerShell 逐字节一致
powershell -File "$root\tools\phase2-rust-verify.ps1"   # 小窗 12 组极值截图与几何审计
powershell -File "$root\tools\phase3-rust-verify.ps1"   # 主窗口 30 组极值截图与几何审计
& "$root\dist\ClevoHelper.exe" --smoke                   # PHASE4 SMOKE PASS
powershell -File "$root\tools\publish-rust.ps1"         # 发布 + SHA-256 + 回归
```
通过标准：Phase 1 `B13/APP2 byte-equal = True`；Phase 2 12 组 + Phase 3 30 组截图 **0 重叠 / 0 横向裁切 / 0 文本溢出**；`--smoke` 退出码 0；单实例第二次启动提示「已在运行」。

## 4. 回滚
将 `dist\ClevoHelper-v6.1-backup.exe` 复制为 `dist\ClevoHelper.exe` 即回到 PowerShell v6.1（SHA-256 见上表）。

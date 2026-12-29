# ClevoHelper v7.0 Phase 4 发布与验收清单

> 提交：`ui: Phase 4 托盘宿主/单实例/热键/看门狗/单文件发布`
> 目标机型：`COLORFUL X17 Pro Max`（X370SN）；单文件 EXE；无 OSD；无 WebView2；无第三方黑名单内核驱动。

## 1. 发布产物
| 文件 | 大小 | SHA-256 | 用途 |
|---|---|---|---|
| `dist\ClevoHelper.exe` | 76,785,062 B | `E0DC77FB0DE131FABD354E9284813C782C48C6CDB4ED09CEECB146C438D37DF9` | **自包含单文件**（net10.0-windows win-x64，内嵌 `InsydeDCHU.dll` + WPF/WinForms 运行时），免安装 |
| `dist\ClevoHelper-fdd.exe` | 3,272,077 B | `DB06F191F9CB48131D92E37C7A78F0BEC7DC434C7EE6DA28B347215C05390F7D` | 框架依赖单文件（需 .NET 10 Desktop Runtime），体积接近原 PowerShell 版 |
| `dist\ClevoHelper-v6.1-backup.exe` | 9,969,664 B | `53AD6D6310A2CA8661BE2151C6CADA11095EDB6FCDDE18A23FB089B3E2EA7ADF` | **应急回滚**：旧版 PowerShell v6.1 |
| `dist\SHA256SUMS.txt` | — | — | 上述三文件校验和 |

## 2. Phase 4 落地内容
- `TrayHost.cs`：托盘图标（双击默认开监控小窗，右键「性能监控小窗 / 显示主面板 / 电源模式 / 显卡模式（二次确认、不自动重启）/ 修复 DCHU 驱动 / 退出」）
- `GlobalHotkeys.cs`：`WH_KEYBOARD_LL` 全局热键（默认关闭，`Dispose` 必卸载；Ctrl+Alt+1~4 切电源，反馈走托盘小窗，无 OSD）
- `AppHost`：单实例 `Mutex(Local\ClevoHelper.Panel.CSharp)`、硬件服务/看门狗/Watcher/托盘/MVVM 组合根；`HardwareService` 后台采样推送至 `MainViewModel` 与 `MiniWindowViewModel` 共享同一份快照
- `BoostWatchdog` 15s 看门狗 + `ProcessExit`/`UnhandledException` 还原风扇
- `app.manifest`：`PerMonitorV2`；`Program.cs` 支持 `--mock-stress`、`--smoke`、`--force-write` / `CLEVOHELPER_FORCE_WRITE=1`

## 3. 回归验证命令与通过标准
```powershell
# Phase 1：Core 协议 + 守卫 + PowerShell 逐字节比对
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\phase1-verify.ps1
# 期望：SELFTEST PASS / B13 byte-equal = True / APP2 byte-equal = True / PHASE1 VERIFY PASS

# Phase 2：托盘小窗横竖排 + 深浅主题 + 100/125/150% DPI 极值
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\phase2-verify.ps1
# 期望：PHASE2 VERIFY PASS

# Phase 3：MainWindow 3 页 + 3 分段 + 深浅主题字典 + 100/125/150% DPI 极值
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\phase3-verify.ps1
# 期望：[dark] STRESS PASS / [light] STRESS PASS / PHASE3 VERIFY PASS

# Phase 4：组合根冒烟（守卫/托盘/主窗口/热键卸载）
.\dist\ClevoHelper.exe --smoke
# 期望：SMOKE guard=True hotkeys=False tray=True main=980x640 / PHASE4 SMOKE PASS，exit=0

# 发布单文件 + SHA-256 + v6.1 备份
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\publish-csharp.ps1
```

## 4. 全量验收证据
- `dotnet build ClevoHelper.sln -c Release`：**0 错误**（CS8625 已修复）
- Phase 1：`SELFTEST PASS`，B13/APP2 与 PowerShell v6.1 逐字节一致
- Phase 2/3：深浅 × 3 页 + 3 分段 + 托盘横竖排 × 100/125/150% DPI 共 42 张截图，**0 重叠 / 0 横向裁切 / 0 垂直裁切**
- Phase 4：`--smoke` 与两个单文件 EXE 均退出码 0；`--mock-stress` 在发布后的 EXE 上 `STRESS PASS`
- 硬件安全：机型守卫、`Channel<WriteCommand>` 串行写队列、block 13 读回校验 + 失败回 EC Auto、显卡 pre-boot 暂存不重启、15s 强冷看门狗、无 OSD 全部保留
- 诊断包脱敏：`DiagnosticsService.Redact` 覆盖序列号/邮箱/用户名/路径，已通过 CLI 自检

## 5. 回滚
将 `dist\ClevoHelper-v6.1-backup.exe` 复制为 `dist\ClevoHelper.exe` 即可回到 PowerShell v6.1（SHA-256 见上表）。

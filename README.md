# ClevoHelper v2.2.8 —— 蓝天 Clevo X370SN 控制中心（Rust 单文件版）

给**七彩虹将星 X17 Pro Max（蓝天 Clevo X370SN 准系统）**做的原生轻量控制中心：
**一个约 6.0 MB 的 Rust 单文件 EXE**，免安装、冷启动极快、无 WebView2 / Electron / Tauri、无 OSD、无第三方黑名单内核驱动。

> 走的全是原厂签名通道：`InsydeDCHU.dll` → `AcpiBridge.sys`（`ACPI\CLV0001`）→ ACPI `_DSM`
> （UUID `93f224e4-fbdc-4bbf-add6-db71bdc0afad`），以及 ITE 键盘灯 HID `048D:8910`（`0xFF89:0xCC`，7 字节 feature report）。
> **每一件操作都写进去再从硬件读回来核对**；机型守卫仅放行序列号含 `X370SN` 的写入，只读监控不限机型。

---

## 下载与运行

| 文件 | 说明 |
|---|---|
| `dist\ClevoHelper.exe` | **v2.2.8 单文件原生 EXE**（内嵌原厂 `InsydeDCHU.dll`、应用图标与头像，首次运行释放到 `%LOCALAPPDATA%\ClevoHelper\lib`） |
| `dist\ClevoHelper-v1.5-backup.exe` | PowerShell v1.5（内部代号 v6.1）应急回滚 |
| `dist\SHA256SUMS.txt` | 上述文件 SHA-256 |

双击运行，GUI 启动即 `FreeConsole()` 脱离终端；托盘双击开监控小窗，右键为电源/显卡/主面板/修复驱动/退出。
校验：`Get-FileHash dist\ClevoHelper.exe -Algorithm SHA256`，与 `dist\SHA256SUMS.txt` 比对。

---

## 功能一览

- **仪表盘**：CPU/GPU 核心卡（真实温度、有效频率、封装功耗、风扇 RPM/占空比，PDH + NVML 进程内直读）；4 档性能释放；场景四联动；风扇自动/最大/自定义；**真 4 节点曲线**（仅 T2/D2、T3/D3 可调，±5，写 block 14 后读回 block 13，失败回 EC Auto）；显卡模式 pre-boot 暂存（**绝不自动重启**）；存储/内存/亮度。
- **灯效与外设**：真 HSV 取色盘 + 彩虹/10 色板 + 方向/亮度/速度 + 快捷预设 + 2 秒白亮测试闪烁自动还原 + 5 个设备开关（触控板/Win 键/FnLock/Win-Fn 交换/NumLock）+ 硬件摘要与一键复制。
  **灯控防熄灭**：灯控芯片断电/S3 唤醒会失忆，程序按 `settings.json → EC 镜像` 自动注入 HID 帧与完整 AppSettings page2 镜像，停摆 ≥45s 自动重注入，并提供「重新注入灯效」手动按钮。
- **电池与系统**：真实 FlexiCharger 充电窗口（EC 阈值白名单 + 0x1E 读回）、旅途临时满充、健康度与单行保养建议、9 个核心开关、运维工具抽屉（脱敏诊断包/配置导入导出/检查更新）、极夜光名片。
- **托盘监控小窗**：横排 520×176 / 竖排 300×320（两行顶栏），可拖动并保存位置，透明度 100/75/50/30%、置顶、仅全屏隐藏，与主窗共享同一份 `Arc<Mutex<TelemetrySnapshot>>`。

---

## 安全护栏

- X370SN 机型守卫（SMBIOS Type 1 + WMI 回退；`--force-write` / `CLEVOHELPER_FORCE_WRITE=1` 逃生门；只读永不拦）
- `crossbeam-channel` 单消费者串行写队列 + 读回校验 + `LastWriteResult` 回填
- 曲线全零帧防呆、失败回 EC Auto；强冷 15s 看门狗与进程退出还原
- 显卡模式为 pre-boot 暂存，在线读回不反映，不自动重启
- 灯无软件读回，保留肉眼核对提示与 2 秒白亮测试闪烁还原
- 无 OSD；单实例互斥；热键默认关闭且退出必卸载

---

## 从源码构建

本机无 MSVC `link.exe` 时使用 MSYS2 MinGW GNU 工具链：

```powershell
winget install -e --id MSYS2.MSYS2
& 'C:\msys64\usr\bin\bash.exe' -lc 'pacman -Sy --noconfirm mingw-w64-x86_64-gcc'
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
rustup default stable-x86_64-pc-windows-gnu
$env:PATH = 'C:\msys64\mingw64\bin;' + $env:PATH
cargo build --release --manifest-path 'C:\Users\yeguang\DSH\ClevoHelper\Cargo.toml'
```

`Cargo.toml` 已开启 `opt-level = "z"` / `lto = true` / `codegen-units = 1` / `strip = true` / `panic = "abort"`。

---

## 验收命令

```powershell
$root = 'C:\Users\yeguang\DSH\ClevoHelper'
powershell -File "$root\tools\phase1-rust-verify.ps1"      # B13/APP2 与 PowerShell 基线逐字节一致
powershell -File "$root\tools\phase2-rust-verify.ps1"      # 小窗 12 组 100/125/150% DPI 极值截图审计
powershell -File "$root\tools\phase3-rust-verify.ps1"      # 主窗 30 组 100/125/150% DPI 极值截图审计
powershell -File "$root\tools\functional-rust-verify.ps1"  # 真机写入+读回+还原
& "$root\dist\ClevoHelper.exe" --dump-snapshot             # 真机遥测 JSON
& "$root\dist\ClevoHelper.exe" --smoke                     # 守卫/托盘/热键/DCHU
powershell -File "$root\tools\publish-rust.ps1"            # 发布 + SHA-256
```

---

## 版本历史

| 公开版本 | 内部代号 | 技术栈 | 要点 |
|---|---|---|---|
| v1.0 – v1.4 | v1.0 – v1.4 | PowerShell + WPF | 基础七页版式、电池报告、设置持久化、键盘灯启动注入（v1.1） |
| **v1.5** | **v6.1** | PowerShell + WPF | 三页签、深浅主题、0 截断审计、真机协议全面校准；**作为回滚基线** |
| **v2.0** | **Rust v7.1** | Rust + eframe/egui | **Rust 重写单文件版**：core/ui/platform 分层、真实读写与读回自检、灯控防熄灭、审阅闭环（P0/P1 竞态与双标题栏修复、UI 减负与列比重排、曲线 44px 避让、状态条降级、运维抽屉、圆形抗锯齿） |
| **v2.1** | **Rust v2.1** | Rust + eframe/egui | 190+ 轮迭代与持续缺陷收敛版 |
| **v2.2** | **Rust v2.2** | Rust + eframe/egui | 子进程管道并发修复、dxva2 FFI 根因修复、图标与托盘菜单修复、按需采样、RAM 检测修复、小窗竖排/默认右上角、外观深/浅选择、运维工具常显、UI 视觉精修与多 DPI 极值审计 |
| **v2.2.1** | **Rust v2.2.1** | Rust + eframe/egui | **修复主面板收进托盘后托盘菜单失效**：托盘事件独立监听线程 + 唤醒隐藏主循环；显示主面板/小窗/电源模式/退出等菜单动作恢复；同时消除隐藏启动时根视口空转占用约 100% 单核 |
| **v2.2.2** | **Rust v2.2.2** | Rust + eframe/egui | **修复灯效注入失败**（`HidP_GetCaps` 成功码判断错误）、**亮度滑杆被旧快照回填**、**电池健康首次查询失败后不重试**；恢复“生成电池报告 / 打开报告”入口 |
| **v2.2.3** | **Rust v2.2.3** | Rust + eframe/egui | **修复灯效方向按钮**：波动模式下右/左/上/下真正下发 HID 帧并持久化；其它模式隐藏无效按钮并提示；修正自定义 HSV 纯色被误判为彩虹 |
| **v2.2.4** | **Rust v2.2.4** | Rust + eframe/egui | **修复自定义取色不自动更换**（HSV 拖动改为松手/单击才写入，消除每帧完整灯效堆积）；**修复测试闪烁**（先临时拉满亮度再全键白亮，2 秒后还原） |
| **v2.2.5** | **Rust v2.2.5** | Rust + eframe/egui | 新增“自启显示主窗”开关（默认关闭=从托盘启动）；“收进托盘”更名“关闭时收进托盘”并补全 Tooltip；调整 9 开关布局 |
| **v2.2.6** | **Rust v2.2.6** | Rust + eframe/egui | 修复 GPU 模式二次映射导致独显显示成动态；当前生效与暂存分离；小窗状态改标“EC电源/EC风扇”；设备开关实时读回并避免点击后被旧快照弹回 |
| **v2.2.7** | **Rust v2.2.7** | Rust + eframe/egui | 修复性能释放/电源切换写入失败：小窗电源按钮接线、电源计划显式 GUID、读回重试、Power+PowerPlan 失败合并；托盘电源同步 Windows 计划 |
| **v2.2.8** | **Rust v2.2.8** | Rust + eframe/egui | 修复风扇曲线“写入失败”：读回校验误拿 `frame[0]`（恒 0）当 T1=40 比较导致所有曲线必然判不一致；改为与 EC 固定值比较并重试读回；修复底栏“展开”按钮被悬停层挡住点击 |

> 版本号映射详见 [docs/VERSION-MAP.md](docs/VERSION-MAP.md)。历史文档中的「v6.1 / v7.0 / v7.1」均为内部代号，分别对应公开版 v1.5 / v2.0。

## 文档索引

- [使用说明.md](使用说明.md) — 使用手册（v2.0 快速上手 + v1.5 历史协议与操作说明）
- [docs/VERSION-MAP.md](docs/VERSION-MAP.md) — 公开版本与内部代号映射
- 持续缺陷收敛审计：[docs/DEFECT-AUDIT-FIXES.md](docs/DEFECT-AUDIT-FIXES.md)
- 百轮专项总览：[docs/ITERATIONS-51-150.md](docs/ITERATIONS-51-150.md)
- 迭代记录：[docs/ITERATIONS-10.md](docs/ITERATIONS-10.md) · [11-20](docs/ITERATIONS-11-20.md) · [21-30](docs/ITERATIONS-21-30.md) · [31-40](docs/ITERATIONS-31-40.md) · [41-50](docs/ITERATIONS-41-50.md) · [51-60](docs/ITERATIONS-51-60.md) · [61-70](docs/ITERATIONS-61-70.md) · [71-80](docs/ITERATIONS-71-80.md) · [81-90](docs/ITERATIONS-81-90.md) · [91-100](docs/ITERATIONS-91-100.md) · [101-110](docs/ITERATIONS-101-110.md) · [111-120](docs/ITERATIONS-111-120.md) · [121-130](docs/ITERATIONS-121-130.md) · [131-140](docs/ITERATIONS-131-140.md) · [141-150](docs/ITERATIONS-141-150.md) · [151-160](docs/ITERATIONS-151-160.md) · [161-170](docs/ITERATIONS-161-170.md) · [171-180](docs/ITERATIONS-171-180.md) · [181-190](docs/ITERATIONS-181-190.md)
- [docs/RUST-V7.1-REVIEW-AND-CHANGELOG.md](docs/RUST-V7.1-REVIEW-AND-CHANGELOG.md) — v2.0（内部 v7.1）审阅结论、逐文件补丁与验收闭环
- [docs/RUST-RELEASE-CHECKLIST.md](docs/RUST-RELEASE-CHECKLIST.md) — 发布产物、SHA-256、回归命令、回滚
- [docs/UI-VISUAL-REFINE-20261231.md](docs/UI-VISUAL-REFINE-20261231.md) — v2.2 UI 视觉精修、信息减负与 100/125/150% DPI 极值截图审计
- [docs/TRAY-MENU-HIDDEN-FIX-20261231.md](docs/TRAY-MENU-HIDDEN-FIX-20261231.md) — v2.2.1 收进托盘后菜单失效的根因、修复与实机验证
- [docs/LED-BRIGHTNESS-BATTERY-FIX-20261231.md](docs/LED-BRIGHTNESS-BATTERY-FIX-20261231.md) — v2.2.2 灯效 HID、亮度滑杆、电池健康与电池报告修复记录
- [docs/LED-DIRECTION-FIX-20261231.md](docs/LED-DIRECTION-FIX-20261231.md) — v2.2.3 灯效方向按钮与自定义纯色修复记录
- [docs/HSV-TEST-BLINK-FIX-20261231.md](docs/HSV-TEST-BLINK-FIX-20261231.md) — v2.2.4 自定义取色写入节流与测试闪烁修复记录
- [docs/AUTOSTART-WINDOW-TOGGLE-20270101.md](docs/AUTOSTART-WINDOW-TOGGLE-20270101.md) — v2.2.5 开机自启显示主窗开关与托盘开关说明
- [docs/STATUS-TRUTH-FIX-20270102.md](docs/STATUS-TRUTH-FIX-20270102.md) — v2.2.6 GPU/EC 状态与设备开关事实对齐修复记录
- [docs/POWER-SWITCH-FIX-20270102.md](docs/POWER-SWITCH-FIX-20270102.md) — v2.2.7 性能释放/电源切换写入失败与电源计划修复记录
- [docs/FAN-CURVE-FIX-20270102.md](docs/FAN-CURVE-FIX-20270102.md) — v2.2.8 风扇曲线写入失败根因与修复记录
- [docs/RUST-V7-REVIEW.md](docs/RUST-V7-REVIEW.md) — 硬件协议逐条与架构说明
- [开发笔记.md](开发笔记.md) — PowerShell 时代协议权威与历史记录
- [archive/README.md](archive/README.md) — 旧版截图、探针与规划文档归档（不参与 v2.0 构建）

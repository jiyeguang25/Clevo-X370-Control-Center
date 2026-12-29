# ClevoHelper v6.0：3 页签架构重构（仪表盘 / 灯效与外设 / 电池与系统）

> 基线：`61c69cd`（v5.3，OSD 已移除、托盘监控小窗为主）
> 目标：5 页 → 3 页，消除密度失衡、局部空洞、卡片套娃与说明冗余；所有 3 页填充率约 75%～85%，左右列底边对齐。

## 1. 架构与迁移清单

### 1.1 受影响文件
| 文件 | 改动 |
|---|---|
| `src/ClevoHelper.ps1` | XAML 3 页签栏与 3 个 ScrollViewer；`$names`；导航/分段切换处理器 `Set-DashSegment`；`$script:LedSel.Tab` 默认值 `'dash'`；自检 Tab 切换 |
| `src/panel-paint.ps1` | 3 页可见性/高亮、`WantMisc`/`WantBright`、各重画块条件、分段曲线绘制条件、`Update-CurveChart` 100°C 右侧边距修复 |
| `src/panel-core.ps1` | `New-ToggleRowXaml` 行距收紧（4→0） |
| `src/panel-selftest.ps1` | `Get-ExpectedWiring` 页签按钮与 `DashSeg0..2` |
| `src/diag-ui-audit.ps1` / `diag-render-ui.ps1` / `diag-layout.ps1` / `diag-tray-test.ps1` | `-Tab` 白名单与映射改为 `dash / rgb / sys` |

### 1.2 导航键映射（旧 5 页 → 新 3 页）
| 旧页 | 新页 | 迁移内容 |
|---|---|---|
| `state`（状态概览） | `dash` | CPU/GPU 大卡、4 张性能释放大卡、场景与自动切换、风扇模式、电源计划、刷新率 |
| `perf`（散热与显卡） | `dash` | 风扇曲线 Canvas、节点 2/3 微调、预设/应用/另存/重置/恢复初始、告警条 → 分段窗格 `风扇曲线`；显卡模式与 pre-boot 说明 → `显卡模式`；内存/存储/亮度 → `存储与亮度` |
| `kb`（RGB 灯效） | `rgb` | 模式/色板/方向/亮度/速度/快捷预设/协议提示 + HSV 取色盘 |
| `batt`（电池管理）→ 设备部分 | `rgb` | 5 个快捷设备 ToggleSwitch + 紧凑硬件摘要 + 一键复制配置 |
| `batt`（电池管理）→ 电池部分 | `sys` | 电量条、充电策略、充电窗口、旅途临时满充、健康度/保养 |
| `sys`（系统与关于） | `sys` | 9 个核心 ToggleSwitch（OSD 已于 v5.3 移除）、运维工具、运行指标、极夜光名片 |

### 1.3 控件名变更
- 移除：`TabBtnState/T/P/TabState`、`TabBtnPerf/T`、`TabBtnKb/T`、`TabBtnBatt/T`、`TabPerf`、`TabKb`、`TabBatt`。
- 新增：`TabBtnDash/T`、`TabBtnRgb/T`、`TabDash`、`TabRgb`、`DashSeg0..2`、`DashSeg0T..2T`、`DashPaneCurve/Gpu/Storage`。
- 保留且位置迁移：`CurveChart`、`Ct2*`/`Ct3*`、`Cp0..3`、`CurveApplyBtn/SaveBtn/ResetBtn`、`RevertBtn`、`CurveWarnBar`、`Gpu*`、`Mem*`、`Vol*Row`、`BrightSlider`、`Chg*`、`TripFull*`、`Bh*`、`Led*`、`Rgb*`、`Ls*`、`Tp/Wk/Fl/Ws/Nl*Sw`、`Auto/Tray/Mini/Idle/Theme/Drawer/Hk/Boost/Wt*Sw`、`About*`、`Run*`、`DiagPackBtn` 等全部保留，`$n` 字典与接线不变。

## 2. 逐页 Grid 规格

### 2.1 仪表盘（`TabDash`）
`ColumnDefinitions: 1* / 1*`，`RowDefinitions: Auto / 1*`：
- Row0 左：CPU 大卡 + GPU 大卡（Padding 12,8，温度行高 32）。
- Row0 右：4 张性能释放大卡（`UniformGrid Columns=4`）+ 场景/自动切换卡。左右底边对齐。
- Row1 左：风扇模式 + 偏差状态条 + 分隔线 + 电源计划（节能/平衡/高性能）+ `刷新率 240 Hz · 2560×1440` 只读标签。
- Row1 右：分段行 `风扇曲线 / 显卡模式 / 存储与亮度` + 3 个互斥窗格：
  - `风扇曲线`：Canvas 高 82，节点 2/3 微调、曲线预设（静音/均衡/满载/自定义）、应用/另存/重置/恢复初始同一行，告警条默认折叠。
  - `显卡模式`：核显/独显/动态 + pre-boot 暂存说明（不自动重启）。
  - `存储与亮度`：内存条、物理磁盘条、亮度滑杆。

### 2.2 灯效与外设（`TabRgb`）
`ColumnDefinitions: 1.05* / 1*`：
- 左列 3 张卡：模式/生效状态/色板/方向、亮度/速度、快捷预设 + 协议提示。
- 右列 `RowDefinitions: Auto / 1*`：HSV 取色盘（150px）+ HEX/RGB + 描边「测试闪烁」；下部 5 个 ToggleSwitch + 紧凑硬件摘要（CPU/内存/机型/BIOS/SN/OS）+ 右对齐「一键复制配置」。
- 摄像头 `cc30wk.exe` 说明与 HID 长文下沉到折叠区，不占主画布。

### 2.3 电池与系统（`TabSys`）
`ColumnDefinitions: 1* / 1*`：
- 左列：跨列电量条；充电策略大卡（最大/推荐/自定义、_START/STOP 双泳道充电窗口、旅途临时满充、健康度/当前容量与保养建议），无卡片套娃。
- 右列 `RowDefinitions: Auto / Auto / 1*`：9 个核心 ToggleSwitch 双列 5 行（无提示文字避免列碰撞）；运维工具栏（导出诊断包/导出配置/导入配置/检查更新）+ 2×2 运行指标；极夜光名片 + 托盘/快捷键速查行。

## 3. 分段切换状态机与主题
- `$script:DashSegment ∈ {0,1,2}`，`Set-DashSegment` 互斥设置 `DashPaneCurve/Gpu/Storage.Visibility` 并以 `Set-Pill ... '#FF7C5CFF'` 高亮胶囊；切回 `0` 时立即 `Update-CurveChart`。
- `Update-Panel` 中 `$tab -eq 'dash' -and $script:DashSegment -eq 0` 才重绘曲线，避免隐藏窗格空算。
- 所有新增胶囊/分段控件沿用 `Set-Pill` 主题画刷缓存；`Apply-Theme` 遍历主窗与托盘小窗，深浅主题同步。

## 4. 护栏与边界
- `Request-Write` 唯一请求槽、block 13 读回校验、失败回 EC Auto、`model-guard.ps1`、15s 强冷看门狗、显卡 pre-boot 暂存不重启、键盘灯无软件读回提示均不变。
- `settings.json` 无新增键，旧键全部兼容；v5.3 已移除 OSD 键。
- 曲线 Canvas 右侧边距 24→38，`100°C` 刻度左移 26px，当前温度标签靠近右缘时自动左置，消除刻度裁切与标签重叠。

## 5. 回归与自检命令
```powershell
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\ClevoHelper.ps1 -SelfTest   # 应接 117 缺 0
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-ui-audit.ps1           # 3 页 0 截断 / 0 遮挡 / 0 滚动裁切
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-tray-test.ps1          # 26/26 PASS
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-v3-hotkeys.ps1         # ALL PASS
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-v3-watcher-boost.ps1   # 52 passed, 0 failed
foreach ($t in 'dash','rgb','sys') {
  powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-render-ui.ps1 -Tab $t
}
powershell -NoProfile -ExecutionPolicy Bypass -File .\src\build-exe.ps1
```

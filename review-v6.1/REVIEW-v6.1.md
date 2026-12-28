# ClevoHelper v6.1 审查文件（开发文档 + 全界面截图）

> 用途：交给第三方做 UI/UX、WPF/PowerShell 工程与硬件安全审查。
> 仓库：`C:\Users\yeguang\DSH\ClevoHelper`，分支 `v1.5-ui-features`，HEAD `a2f5ece+`（v6.1），产物 `dist\ClevoHelper.exe` 9,736 KB（34 个脚本 + `InsydeDCHU.dll` + 18 个驱动文件内嵌，单文件可分发）。
> 截图说明：全部为 **1470×960（150% DPI，与真机一致）离屏渲染**，主界面 980×640 逻辑像素，托盘小窗 520×176 / 300×290 逻辑像素。

---

## 一、项目定位与机型事实

给 **七彩虹将星 X17 Pro Max（蓝天 Clevo X370SN 准系统）** 做的轻量控制中心，替代原厂 Control Center。免安装、无遥测、无 WebView2、无第三方黑名单内核驱动。

| 项 | 实测值 |
|---|---|
| DMI 型号 | `COLORFUL X17 Pro Max` |
| 序列号 | `NKX370SNVG0000003C00530`（机型守卫认 `X370SN`） |
| BIOS | `1.07.10TCOLO`（Insyde） |
| CPU / GPU | i9-13900HX / RTX 4080 Laptop |
| 风扇 / 键盘 | 2 风扇（CPU+GPU1）/ ITE `048D:8910` 逐键 RGB（0xF3） |
| 核心通道 | `InsydeDCHU.dll` → `AcpiBridge.sys`（`ACPI\CLV0001`）→ ACPI `_DSM`（UUID `93f224e4-fbdc-4bbf-add6-db71bdc0afad`） |
| 键盘灯通道 | HID `048D:8910` UsagePage `0xFF89` / Usage `0xCC`，7 字节 feature report `[0xCC,cmd,d0,d1,d2,d3,0x00]` |

**与参考项目（OpenRevo / RevoHelper）的差异**：OpenRevo 面向同方/宝龙达模具，靠原始 EC 寄存器 + `\\.\ACPIDriver` / WMI mailbox；RevoHelper 靠机械革命官方 GCU 服务。X370SN 没有这些通道，因此只借鉴界面与纯软件功能，硬件层完全基于本机实测逆向。

---

## 二、不可破坏的硬约束（当前版本全部满足）

1. **单文件 EXE + dot-source 共享作用域**：`$script:PanelModules` 与 `build-exe.ps1` 的 `$scripts` 必须同步；新增设置键必须同步默认值与 JSON 白名单。
2. **唯一写请求槽**：`$script:Sync.Pending` + `Request-Write` 串行写入 + `$script:Sync.LastWrite` 读回校验；禁止在 `Update-Panel` 内直接调底层写函数。
3. **机型守卫**：`model-guard.ps1`（非 X370SN 仅只读监控，除非显式逃生门）。
4. **风扇曲线**：仅写 block 14 中间两节点（T2/D2、T3/D3），T1/D1、T4/D4 由 EC 固定；全零帧触发 fail-safe 满速；写后读回 block 13 校验，失败自动交回 EC Auto。
5. **显卡模式**：仅 pre-boot 暂存，在线读回不反映暂存值，**严禁自动重启**。
6. **键盘灯**：无软件读回，UI 固定提示肉眼核对。
7. **一键强冷**：15 秒看门狗，超时/退出/关闭还原原风扇模式。
8. **深浅主题**：可视树画刷缓存与还原，托盘小窗同步。
9. **OSD 已于 v5.3 彻底移除**：`panel-osd.ps1`、`OsdEnabled/OsdDuration/OsdPos` 设置键、游戏 OSD 开关与全部触发调用均已删除，反馈以托盘监控小窗为主。

---

## 三、版本演进

| 版本 | 提交 | 主题 |
|---|---|---|
| v4.0 | `9fbb17f` | 6 页制；正式主面板 OpenRevo 布局 / 托盘小窗 RevoHelper 布局；修复小窗 XAML 非法 `VerticalAlignment="Baseline"` |
| v5.0 | `17c35f6` | 按 6 张真机截图重排全页、状态条胶囊化、开关语义统一、曲线预设、RGB 槽位、旅途临时满充、诊断包 |
| v5.1 | `1fa8ce0` | 方案 A：5 页签密度重构 + 15 组单滑块 ToggleSwitch |
| v5.2 | `ab49231` | 全局字号与灰阶对比度提升；离屏渲染改 150% DPI 1470×960 |
| v5.3 | `61c69cd` | 彻底移除 OSD，改以托盘监控小窗为主；托盘双击默认开小窗 |
| **v6.1** | **`a2f5ece+`** | **3 页签架构重构：仪表盘 / 灯效与外设 / 电池与系统 + 仪表盘分段调度区** |

---

## 四、当前 3 页架构与全界面截图

### 4.1 页 1：仪表盘（`dash`）

上半双列共享行高（CPU/GPU 双核心卡 ｜ 4 张性能释放大卡 + 场景/自动切换）；下半左侧风扇模式 + 偏差状态条 + 电源计划 + 240Hz 刷新率只读标签；右侧为分段切换调度区。

![仪表盘 - 风扇曲线](images/01-dash-curve.png)

![仪表盘 - 显卡模式](images/02-dash-gpu.png)

![仪表盘 - 存储与亮度](images/03-dash-storage.png)

分段状态机：`$script:DashSegment ∈ {0,1,2}`，`Set-DashSegment` 互斥切换 `DashPaneCurve/Gpu/Storage.Visibility`；仅 `dash` 且段 0 时重绘曲线。曲线 Canvas 右侧边距 38px 修复 `100°C` 刻度裁切；节点 2/3 ±5 微调、静音/均衡/满载/自定义预设、应用/另存/重置/恢复初始与告警条完整闭环。

### 4.2 页 2：灯效与外设（`rgb`）

左列模式/生效状态/色板/方向、亮度/速度、快捷预设与协议提示；右列 HSV 取色盘 + HEX/RGB + 描边「测试闪烁」+ 5 个快捷设备 ToggleSwitch + 紧凑硬件摘要与一键复制配置。摄像头 `cc30wk.exe` 长文下沉折叠区。

![灯效与外设](images/04-rgb-peripherals.png)

### 4.3 页 3：电池与系统（`sys`）

左列充电策略大卡（最大/推荐/自定义、开始/停止双泳道充电窗口、旅途临时满充、健康度/当前容量与保养建议）；右列 9 个核心 ToggleSwitch 双列、运维工具栏（导出诊断包/导出配置/导入配置/检查更新）、运行指标与极夜光名片。

![电池与系统](images/05-battery-system.png)

### 4.4 托盘性能监控小窗（RevoHelper 风格）

独立 WPF 置顶小窗，复用 `$script:Sync.Snapshot`，不另开 DCHU 通道；CPU/GPU 温度·使用率·功耗·频率·风扇 + 负载条、内存/电量、4 档电源快切；支持横排/竖排、置顶、透明度（100/75/50/30%）、仅全屏隐藏；托盘双击默认唤起小窗，右键菜单含「性能监控小窗 / 显示主面板 / 电源模式 / 显卡模式 / 修复 DCHU 驱动 / 退出」。

![托盘小窗 - 横排](images/06-tray-mini-row.png)

![托盘小窗 - 竖排](images/07-tray-mini-column.png)

---

## 五、功能体系与数据结构

- **电源/风扇/场景**：4 档电源模式、自动/最大/自定义风扇、3 档一键场景 + 插拔电源自动切换；曲线预设（静音/均衡/满载/自定义 + 另存）+ 失败回 EC Auto。
- **RGB**：5 种模式、色板/HSV 工坊、3 个快捷预设槽位、测试闪烁（2 秒白亮自动还原）。
- **电池**：最大/推荐/自定义充电窗口、旅途临时满充状态机（充满 100% / 拔电 / 重启自动还原）、容量历史与保养建议。
- **外设与系统**：9 + 5 = 14 个单滑块 ToggleSwitch、Windows 电源计划、只读刷新率、一键复制脱敏配置、诊断包导出、配置导入/导出、WH_KEYBOARD_LL 全局热键、Watcher 自动规则、空闲自动省电、深浅主题。
- **托盘小窗**：见 4.4。

### `settings.json` 主要键
```
StartToTray, FanCurve, Led, Saved, SceneAuto, SceneOnAc, SceneOnBat,
MiniWindow, IdleAuto, MiniDrawer(默认1=双击开小窗), Theme, MiniLayout, MiniOpacity,
MiniTopmost, MiniFullscreenOnly, Hotkeys, BoostWatchdogSec(15),
WatcherEngine, Watchers, TripFullCharge, FanPresets, LedSlots, StatusCompact
```
> v5.3 已移除 `OsdEnabled/OsdDuration/OsdPos`；v6.1 无新增设置键。

---

## 六、验证结果（当前 HEAD）

| 检查 | 结果 |
|---|---|
| `-SelfTest` | exit=0，接线 **117/117 缺 0**，托盘叶子 11，探测器 ok，无 `PAINT-ERR` / `V3-INIT-ERR` |
| `diag-ui-audit.ps1` | 3 页（dash/rgb/sys）**0 截断 / 0 遮挡 / 0 滚动裁切** |
| 浅色主题 UI 体检 | 3 页 `clipped=0` |
| `diag-tray-test.ps1` | **26/26 PASS**（含托盘小窗横竖排/透明度/仅全屏、OSD 已移除断言） |
| `diag-v3-hotkeys.ps1` | **ALL PASS**（含 `panel-osd.ps1` 与 `OsdEnabled` 不存在断言） |
| `diag-v3-watcher-boost.ps1` | **52 passed, 0 failed** |
| `build-exe.ps1` | 9,736 KB，34 脚本 + `InsydeDCHU.dll` + 18 驱动 |
| 真机基线 | 电源 2 / 风扇 6 / 显卡 2 / 充电 70–80% / 键盘灯关闭（亮度 4、速度 1） |

### 自检命令
```powershell
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\ClevoHelper.ps1 -SelfTest
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-ui-audit.ps1
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-tray-test.ps1
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-v3-hotkeys.ps1
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-v3-watcher-boost.ps1
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-render-ui.ps1 -Tab dash|rgb|sys
powershell -NoProfile -ExecutionPolicy Bypass -File .\src\build-exe.ps1
```

---

## 七、已知限制与审查关注点

1. **键盘灯无软件读回**：写入成功只代表 AppSettings 镜像一致，颜色/动效必须肉眼核对；测试闪烁 2 秒后自动还原。
2. **显卡模式 pre-boot**：暂存值在线读不到，不自动重启；托盘与面板均有二次确认。
3. **风扇曲线风险**：仅 T2/D2、T3/D3 可调；写入失败必须回 EC Auto；高温时应用预设会拦截提示。
4. **Watcher / 全局热键默认关闭**：需用户主动开启；钩子在窗口 Closed 时卸载。
5. **深浅主题**：`Apply-Theme('dark')` 只还原已缓存画刷，避免对无缓存元素误套浅色。
6. **建议审查**：3 页密度与左右底部对齐、分段切换的状态同步、托盘小窗与主题一致性、`Request-Write` 并发竞态、打包清单与单文件分发完整性。

## 八、配套文档
- `开发笔记-v4.0.md`：v4.0 时期的完整技术笔记（协议资产、历史决策）
- `docs/THREE-TAB-ARCHITECTURE.md`：3 页签架构迁移清单与 Grid 规格
- `docs/OSD-REMOVAL-AND-MINIWINDOW.md`：OSD 移除与托盘小窗强化清单
- `docs/V4.0-UI-FUNCTION-OPTIMIZATION-PLAN.md`：早期 v5.0 优化方案

---

## 九、v6.1 改进落地摘要（相对 v6.0 审查包）

1. **托盘小窗 P0**：竖排顶栏改双行分区，消除「竖排/置顶」与标题叠字；底部内存/状态在 300px 竖排拆两行；满载快照（100°C/9999RPM/100%/350W）单行不溢出。
2. **仪表盘 P0**：`TabDash` 根 Grid 固定 471px 使 3 个分段左右底边严格对齐；曲线右边界 -48、100°C 标签左移；全局底栏默认折叠为短胶囊。
3. **灯效与外设 P1**：硬件摘要标签统一 `#FFC4CDE0`/11.5px 并加列间距，Windows 行省略+Tooltip，复制按钮内边距对齐。
4. **电池与系统 P1**：日志位置智能省略保留文件名；左右列底边拉齐；**修复充电窗口 100% 刻度右移 66px 压到右侧按钮的真实重叠 BUG**。
5. **审计补盲**：`diag-ui-audit.ps1` 纳入托盘小窗横/竖排 + 满载快照，任意文本/按钮相交面积 >0 即告警；`diag-render-ui.ps1 -Extreme` 支持极端快照渲染。
6. **回归**：SelfTest 117/117、UI 体检 3 页 + MINI 两态 0 问题、浅色 clipped=0、托盘 27/27、热键 ALL PASS、Watcher/强冷 52/52。
7. **发布 SHA-256**：`53AD6D6310A2CA8661BE2151C6CADA11095EDB6FCDDE18A23FB089B3E2EA7ADF`

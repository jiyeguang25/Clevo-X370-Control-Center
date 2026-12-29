# ClevoHelper v2.0（Rust，内部代号 v7.0/v7.1）开发信息与审阅说明

> 面向代码审阅者（"大佬帮我看看"）的完整技术说明。
> 目标机：`COLORFUL X17 Pro Max` / Clevo X370SN，BIOS 1.07.10TCOLO，i9-13900HX + RTX 4080 Laptop。
> 基线：仓库内 PowerShell v6.1（`src/*.ps1`）、`开发笔记.md`、`使用说明.md`、GitHub `v1.1`（`82273ca`）、`review-v6.1/images/` 7 张 150% DPI 截图。

---

## 1. 为什么重写、目标与现状

C#/WPF v7.0 曾因体积 76 MB、UI 占位骨架被放弃；现为 **Rust 单文件原生 EXE**（`eframe/egui` glow 后端，无 WebView2/Electron/Tauri，无第三方黑名单内核驱动）：

| 指标 | 目标 | 当前 |
|---|---|---|
| Release EXE | 5–15 MB | ~5.9 MB（内嵌 `InsydeDCHU.dll` + 128×128 头像） |
| 冷启动 | 极快 | 无 .NET/浏览器运行时，GUI 启动即 `FreeConsole()` 脱离终端 |
| 布局红线 | 0 截断 / 0 叠字 | 42 组 `--mock-stress` 极值截图几何断言全绿（100/125/150% DPI） |
| 真机读写 | 全链路 + 读回校验 | `--functional-test --apply` 10 项写入+读回+还原 PASS |

---

## 2. 工程目录树

```
Cargo.toml                  opt-level="z" / lto / codegen-units=1 / strip / panic="abort"
src/
  main.rs                   PerMonitorV2、CLI、FreeConsole、组合根
  core/                     零 UI 依赖
    guard.rs                SMBIOS Type1 + WMI 回退读序列号（含 X370SN 才放行）
    dchu.rs                 libloading 动态加载 InsydeDCHU.dll，写入口统一守卫
    protocol.rs             block12/13/14、WMI121、cmd4 0x15/0x16/0x19/0x1E/0x1F、page2 镜像
    hid_led.rs              SetupAPI 枚举 048D:8910 / 0xFF89:0xCC + 7 字节 feature report
    telemetry.rs            不可变 TelemetrySnapshot + 1s 采样线程 + Arc<Mutex> 共享
    pdh.rs / nvml.rs        CPU 有效频率/利用率/RAPL 功耗、GPU 时钟/功耗/利用率
    os.rs                   Win32 电池/RAM/NumLock/触控板、WMI 亮度/电池健康、脱敏诊断包
    smoother.rs             EMA + 死区（1°C / 1W / 30RPM）
    worker.rs               crossbeam-channel 单消费者串行写队列 + 读回 + 15s 强冷看门狗
    watcher.rs              声明式规则（默认关闭，30s 冷却）
    settings.rs             serde 强类型 settings.json（含 Led 段，兼容 PowerShell 配置）
    selftest.rs             --functional-test --apply 真机读写读回自检
  ui/
    canvas.rs / widgets.rs  绝对坐标自绘画布 + 叶子控件几何审计
    assets.rs               内嵌 avatar.png + 1px 羽化抗锯齿圆盘纹理
    theme.rs                Microsoft YaHei UI + Consolas 等宽数字 + 深浅主题
    audit.rs                重叠/裁切/文本溢出检测
    main_win.rs / dash.rs / curve.rs / rgb.rs / system.rs / main_state.rs
    mini.rs / app.rs / stress.rs / runtime.rs
  platform/
    instance.rs             单实例 Mutex(Local\ClevoHelper.Panel.Rust)
    tray.rs                 tray-icon 托盘菜单
    hotkeys.rs              WH_KEYBOARD_LL（默认关闭，退出必卸载）
    win32.rs                分层透明度 / 置顶 / 仅全屏判定
```

---

## 3. 硬件协议逐条（来源与读回）

| 功能 | 帧 | 读回校验 |
|---|---|---|
| 遥测 | `GetDCHU_Data_Buffer(12, 256)`：`[2..3] cpu rpm raw`、`[4..5] gpu raw`、`[16] cpu duty`、`[18] cpu temp`、`[21] gpu temp`；RPM = `round(60/(raw*5.565217391304348e-5)*2)` | 逐字节与 PowerShell `Get-ClevoTelemetry` 一致 |
| 曲线读 | `GetDCHU_Data_Buffer(13, 256)`：`[16..23]` 为 CPU 4 节点 T/D（raw 0-255） | 默认值 `40/71 61/105 88/150 100/255` |
| 曲线写 | `SetDCHU_DataEx(14, 256B frame, 256B out)`；`[0x02..0x05]` T2/D2/T3/D3（D 为百分比×255/100），`[0x0E..0x1F]` 3 组斜率（高字节在前，`R=round((Dhi-Dlo)/(Thi-Tlo)*2.55*16)`） | 切 Custom(6) 后等 450ms 读 block13 比对；失败回 EC Auto(0) |
| 电源/风扇/偏移 | `SetDCHU_Data(121, [value,0,0,sub], 4)`：sub 1=FanMode、14=FanOffset、25=PowerMode、34=LoadDefaults、41=AntiDust | 同步写 AppSettings 0x405 / 0x407 / 0x101 后读回该字节 |
| 显卡模式 | `SetDCHU_DataEx(4, [0x15,...], out)` 读当前模式+支持位图；`[0x16, mode(1..4), ...]` 暂存 | pre-boot 值，在线读回不反映暂存；**不自动重启** |
| FlexiCharger | `SetDCHU_DataEx(4, [0x1E,...], out)` 读 enable/start/stop + EC 允许的阈值表；`[0x1F, enable, start, stop]` 写 | 写后 300ms 再读 0x1E 比对；阈值不在 EC 允许表则拒绝 |
| 键盘设置 | `SetDCHU_DataEx(4, [0x19, fn, win, swap], out)` + AppSettings page1 `0x24..0x26`（1=开/启用，2=关/禁用） | 读回镜像 |
| 键盘灯 | SetupAPI 枚举 `VID_048D&PID_8910&col02`（UsagePage `0xFF89` / Usage `0xCC` / feat 7）；`HidD_SetFeature([0xCC, cmd, d0..d3, 0])`；亮度/速度 `0x09` 先行，ClearColor `0x00 0x0C`，波浪 `0x15 0xA1+dir`（彩虹 `0x71+dir`）、呼吸 `0x0A 0xAA`、循环 `0x00 0x02`、静态逐键 `0x01 keyId R G B` | 灯无软件读回；完整写 AppSettings page2 `0x20..0x4F`（Status/Effect/Speed/Bright/Color）作为镜像核对 |
| 亮度 | WMI `WmiMonitorBrightnessMethods.WmiSetBrightness` | 读回 `WmiMonitorBrightness.CurrentBrightness` |
| 触控板 | HKCU `PrecisionTouchPad\Status\Enabled` + Ctrl+Win+F24 | 注册表读回 |
| NumLock | `SendInput(VK_NUMLOCK)` | `GetKeyState` 读回 |

**机型守卫**：`ModelGuard` 从 SMBIOS Type 1 读序列号（本机 `GetSystemFirmwareTable` 返回 0，回退 WMI 读 `NKX370SNVG0000003C00530`），仅含 `X370SN` 放行；`--force-write` / `CLEVOHELPER_FORCE_WRITE=1` 逃生门；只读路径永不拦截。

---

## 4. 交互反馈与状态一致性设计（本次重点修订）

1. **模式高亮不会被旧状态卡住**：
   - `MainState::sync_from_snapshot` 从真实快照同步 `power_mode / fan_mode / gpu_mode / charge_* / dev_toggles`；
   - 场景按钮高亮在电源模式被别处改动时自动清除；
   - 风扇曲线编辑引入 `curve_dirty`：用户点 ±5 或预设后暂停秒级同步覆盖，直到 block13 读回一致才解除；±5 步长与默认节点（60/45、85/60）均为 5 的倍数。
2. **交互反馈**：所有 chip / toggle / 按钮支持 hover 提示；状态胶囊以绿点 `✓` / 红点 `✕` 显示最后一次写入结果（成功/失败均由 Worker `LastWriteResult` 回填），可展开查看历史日志。
3. **灯控防熄灭（对齐 GitHub v1.1）**：灯控芯片断电/S3 唤醒即失忆，EC page2 镜像仍在；启动时按 `settings.json → EC 镜像（彩虹判据：支持彩虹且 RGB=0/0/0 → 固件调色板）` 注入 HID + 完整 page2 镜像；停摆 ≥45s 判定睡眠唤醒自动重注入；灯效页提供「重新注入灯效」手动按钮；每次改灯持久化 `settings.json.led`。
4. **终端**：GUI 启动即 `FreeConsole()`，关闭 Windows 附带的终端不会连带关闭面板；CLI 模式保留控制台输出用于验收脚本。
5. **头像与信息图标**：RGB 页只保留「硬件摘要」（对齐 v6.1 `04-rgb-peripherals.png`）；「极夜光」头像名片仅在「电池与系统」页出现一次，使用工作区 `src/avatar.png` 内嵌。
6. **圆形抗锯齿**：HSV 色盘边缘 1px alpha 羽化；所有色板圆点/彩虹环/ToggleSwitch 圆点改用预生成 1px 羽化圆盘纹理 + tint 着色，消除多边形锯齿。
7. **性能小窗**：横排 520×176 / 竖排 300×320，竖排顶部严格两行；标题栏可拖动并持久化位置（`mini_pos_x/y`）；横竖切换、置顶、仅全屏隐藏、透明度 100/75/50/30% 均生效；SharedSnapshot 与主窗共享。

---

## 5. 验证与证据

```powershell
$root = 'C:\Users\yeguang\DSH\ClevoHelper'
powershell -File "$root\tools\phase1-rust-verify.ps1"      # B13/APP2 与 PowerShell v6.1 逐字节一致
powershell -File "$root\tools\phase2-rust-verify.ps1"      # 小窗 12 组极值截图/几何审计
powershell -File "$root\tools\phase3-rust-verify.ps1"      # 主窗 30 组极值截图/几何审计
powershell -File "$root\tools\functional-rust-verify.ps1"  # 真机写入+读回+还原
& "$root\dist\ClevoHelper.exe" --dump-snapshot             # 真机遥测 JSON
& "$root\dist\ClevoHelper.exe" --smoke                     # 单实例/托盘/热键/DCHU
```

真机功能自检结果（`--functional-test --apply`）：电源、风扇、曲线、充电窗口、键盘镜像、显卡暂存、触控板、亮度、HID 灯全部 `PASS`；`WARN` 仅 NumLock `SendInput` 在本无交互桌面会话返回 Win32 err=5（交互式登录下可用）。

---

## 6. 已知限制与希望审阅者重点看的点

1. **NumLock**：无交互桌面会话下 `SendInput` 被拒（err=5），代码里如实回报读回状态，不谎称成功；请确认交互式登录下行为。
2. **仅全屏隐藏**：当前以「前景窗口覆盖整个主屏幕」判定全屏，对窗口化全屏游戏可能漏判；若需要更精确，建议改为按进程/窗口类白名单。
3. **显卡模式在线校验**：协议本身不支持（pre-boot 值），当前按 v6.1 如实告知「需重启生效，不会自动重启」。
4. **CPU 有效频率/功耗**：依赖 PDH `\Processor Information(_Total)\% Processor Performance` 与 `\Energy Meter(rapl_package0_pkg)\Power`；若换了 CPU/驱动导致计数器改名，会自动降级为 `None`（GUI 显示 `--`）。
5. **FFI 缓冲区防护**：`Dchu::get_buffer/read_app_settings` 与 `protocol::cmd4` 均预留额外尾部空间；PDH/OS 结构体带 `_pad`，避免原生写入越界（此前曾造成偶发 access violation，已修复并连续 5 次 `--dump-snapshot` 验证稳定）。
6. **审阅建议重点**：`worker.rs execute()` 的写入顺序与读回判据、`protocol.rs build_curve_frame/patch_led_mirror` 的字节布局、`runtime.rs` 的 LED 注入与 S3 看门狗、`settings.rs` 与 PowerShell v1.1/v6.1 配置的双向兼容。


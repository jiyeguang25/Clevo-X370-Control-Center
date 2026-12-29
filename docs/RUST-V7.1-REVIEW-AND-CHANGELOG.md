# ClevoHelper v2.0（Rust，内部代号 v7.1）审阅结论、逐文件补丁与验收闭环

> 公开版本 v2.0；基线 v7.0（`c0aea14`），单文件 ~5.9 MB，无 OSD，目标机 `COLORFUL X17 Pro Max`/X370SN。
> 本版：代码/安全审阅 + UI 减负重排合并执行，发布 EXE `6,012,416 B`，SHA-256 `C9B1A41C0BC8286B0D9FB74E4075BA80773E5AD907EA875FC8BFDF30CC20EC4E`。

---

## 一、审阅结论清单（P0 / P1 / P2）

| 级别 | 问题 | 触发条件 | 风险 | 修复 |
|---|---|---|---|---|
| **P0** | 双标题栏 | 主窗口 `with_title` 未关原生装饰，同时自绘顶栏 | 顶部空间浪费、视觉重复 | `main.rs` `.with_decorations(false)`；`main_win.rs` 自绘顶栏 `ViewportCommand::StartDrag` 可拖动，保留 `−`/`×` |
| **P0** | `curve_dirty` 与串行队列竞态 | 连续点预设/±/应用，Worker 尚未执行完前一次 Curve，秒级快照提前匹配旧值 | 编辑中的节点被回读覆盖，或误判"已应用" | `MainState::curve_last_edit_at` 记录最后编辑时刻；`runtime.rs` 仅认 `last_write.kind==Curve && ok && at >= curve_last_edit_at` 且 block13 匹配才解除编辑锁；强冷超时 `Boost&&!ok` 亦解除 |
| **P1** | 强冷 15s 超时回退与曲线编辑锁冲突 | 强冷看门狗超时还原风扇模式，但编辑锁未清 | 状态与面板高亮不一致 | `runtime.rs` 检测 `Boost&&!ok` 强制 `curve_dirty=false`，状态胶囊显示还原结果 |
| **P1** | S3 唤醒重注入缺少防抖 | 唤醒后电源/通知抖动连续触发 ≥45s 停摆判定 | 重复 HID 帧刷写 | `RuntimeApp::last_led_inject_at`，唤醒注入最小间隔 5s |
| **P1** | 仅全屏判定可能误判桌面/资源管理器 | 前景窗口恰为全屏 Shell/Explorer | 小窗被误隐藏 | `platform/win32.rs` 用 `GetClassNameW` 排除 `Progman/WorkerW/Shell_TrayWnd/CabinetWClass/ConsoleWindowClass` |
| **P1** | 状态条噪音过高、长解释占画布 | 每次写入后 AppSettings 回读长消息直接占据底部胶囊 | 抢主画布视觉权重 | 胶囊降级为 `✓`/`✕` + 极短结果词（`ellipsis_middle(...,18)`），全文与历史收进「展开」区；长协议/S3/日志路径收进 `Tooltip` |
| **P1** | 低频运维按钮占主画布 | 导出诊断包/导入导出常驻系统页 | 主画布失焦 | 收敛为单个「运维工具」抽屉按钮，点击展开 4 个子操作 |
| **P1** | BIOS 孤立悬浮、双处身份信息 | RGB 页硬件摘要与系统页极夜光名片重复头像 | 视觉噪音 | RGB 页只保留硬件摘要（对齐 v6.1 `04-rgb-peripherals.png`），CPU/BIOS、SN/内存按双列对齐；头像名片仅系统页一处，使用真实 `src/avatar.png` |
| **P2** | 圆形锯齿 | `circle_filled` 多边形细分 + HSV 色盘硬边 | 色盘/色板/开关圆点有锯齿 | `ui/assets.rs` 1px alpha 羽化圆盘纹理 + tint 着色；HSV 色盘边缘 1px 羽化 |
| **P2** | NumLock 非交互会话 err=5 | 无交互桌面下 `SendInput` 被拒 | 无法在线回读 | 如实回报 `SendInput` 结果与 `GetKeyState` 读回，自检标 `WARN` 不伪装成功 |
| **P2** | PDH/NVML 缺失 | 计数器改名或 nvml.dll 不可用 | 数值变 `--` | 自动降级 `None`，不影响其余指标与写队列 |

**已复核无缺陷项**：`ModelGuard` 仅放行 `X370SN` 且只读永不拦；`worker.rs` 全部分支均回填 `LastWriteResult`；`protocol.rs build_curve_frame` 斜率公式与 `patch_led_mirror` 偏移逐字节对齐 v6.1；FlexiCharger 阈值白名单由 EC `0x1E` 返回且 `set_flexi_charger` 拒绝表外值；`FreeConsole()` 仅在 GUI 分支调用，CLI 验收输出不受影响；`hid_led.rs` 严格过滤 `048D:8910 / 0xFF89:0xCC` 命令集合。

---

## 二、逐文件改动与关键补丁

| 文件 | 改动 |
|---|---|
| `src/main.rs` | 主窗口 `.with_decorations(false)` 消除双标题栏；`FreeConsole()` 保持仅 GUI 分支；`last_led_inject_at` 初始化 |
| `src/ui/main_win.rs` | 自绘顶栏 `Sense::drag()` + `ViewportCommand::StartDrag`；状态胶囊 `✓`/`✕` + 极短结果词 + `text_tip` 全文 |
| `src/ui/dash.rs` | 统一 `16px` 内边距 / `12px` 间距；上半 `LEFT_X=16,LEFT_W=435` / `RIGHT_X=463,RIGHT_W=501`（1:1.15）；下半 `BOT_LEFT_X=16,BOT_LEFT_W=404` / `BOT_RIGHT_X=432,BOT_RIGHT_W=532`（0.95:1.25），底边同为 584；健康条文案精简为「曲线正常」 |
| `src/ui/curve.rs` | `PX=460,PW=460`，100°C 在 x=920，距卡片右 964 恰留 **44px**；`100°/100%` 宽 52px 右对齐；`现在 xx°C` 限幅至 `PX+PW-68` 与 100° 标签避让；节点 2/3 与预设/操作行按新列宽重排 |
| `src/ui/rgb.rs` | HSV 色盘 r=76 放大且下移中心避免与标题重叠；协议长文/S3 说明收进 Tooltip；硬件摘要双列对齐（CPU|BIOS、SN|内存）；「重新注入灯效」保留 |
| `src/ui/system.rs` | 保养建议收敛为 1 条 + Tooltip；日志路径缩短 + Tooltip；4 个运维按钮收敛进 `ops_open` 抽屉；左右列底边对齐 584 |
| `src/ui/mini.rs` | 竖排顶栏严格两行；窄宽状态串短标签 `电源 · 风扇 · 电量%`；标题栏拖动请求 |
| `src/ui/assets.rs` | 内嵌 `src/avatar.png` + 1px 羽化抗锯齿圆盘纹理缓存，`Canvas::circle` 统一替换 |
| `src/ui/main_state.rs` / `src/ui/runtime.rs` | `curve_last_edit_at`、`curve_dirty`、`ops_open`、`last_led_inject_at`；队列竞态与 S3 防抖；小窗位置持久化 |
| `src/platform/win32.rs` | `GetClassNameW` 排除 Shell/Explorer 类，避免仅全屏隐藏误判 |
| `src/core/settings.rs` | 新增 `mini_pos_x/mini_pos_y` 与 `led` 段，双向兼容 PowerShell v1.1/v6.1 |

---

## 三、验证与发布闭环

```powershell
$root = 'C:\Users\yeguang\DSH\ClevoHelper'
$env:PATH = 'C:\msys64\mingw64\bin;' + $env:PATH
cargo build --release --manifest-path "$root\Cargo.toml"
powershell -File "$root\tools\phase1-rust-verify.ps1"      # B13/APP2 逐字节一致
powershell -File "$root\tools\phase2-rust-verify.ps1"      # 小窗 12 组 100/125/150% DPI 截图审计
powershell -File "$root\tools\phase3-rust-verify.ps1"      # 主窗 30 组 100/125/150% DPI 截图审计
powershell -File "$root\tools\functional-rust-verify.ps1"  # 真机写入+读回+还原
& "$root\dist\ClevoHelper.exe" --dump-snapshot             # 真机遥测 JSON
& "$root\dist\ClevoHelper.exe" --smoke                     # 守卫/托盘/热键/DCHU
powershell -File "$root\tools\publish-rust.ps1"            # 发布 + SHA-256
Get-FileHash "$root\dist\ClevoHelper.exe" -Algorithm SHA256
```

### 本轮实测结果
- `phase1`：SELFTEST PASS，`B13/APP2 byte-equal = True`
- `phase2`：12 组极值截图（100°C / 9999 RPM / 100% / 120.5W / 长路径）**0 重叠 / 0 裁切 / 0 文本溢出**
- `phase3`：30 组极值截图（3 页 × 3 分段 × 深浅 × 100/125/150% DPI）**0 重叠 / 0 裁切 / 0 文本溢出**
- `functional-rust-verify`：电源/风扇/曲线/充电窗口/键盘镜像/显卡暂存/触控板/亮度/HID 灯 **PASS**，NumLock `WARN`（无交互桌面 err=5）
- `--dump-snapshot`：CPU 97°C / 3.72 GHz / 70.9 W / 5908 RPM，GPU 75°C / 2355 MHz / 163.9 W（真机实时）
- `--smoke`：`PHASE4 SMOKE PASS`
- 发布：`dist\ClevoHelper.exe` `6,012,416 B`，SHA-256 `C9B1A41C0BC8286B0D9FB74E4075BA80773E5AD907EA875FC8BFDF30CC20EC4E`




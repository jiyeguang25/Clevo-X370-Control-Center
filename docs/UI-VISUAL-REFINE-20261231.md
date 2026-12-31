# ClevoHelper Rust UI 视觉精修与信息减负（2026-12-31）

最终安装版本：6,428,672 字节，SHA-256 `7330DCD19390EDFBE7EFFE5D9E2EC4F626E084CFD622E37440FA8953578BBA2C`
上一版备份：`C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper-v2.2-ui-refine-backup-20261231-154219.exe`（`AA63AC5B…9E70`）

## 一、修改文件清单

- `src/ui/theme.rs`：圆角/字号常量；新增源码级缺字形符号回归测试（禁止 `✓ ✕ ≠ ↔ □` 等）。
- `src/ui/canvas.rs`：卡片圆角 10、按钮圆角 6；新增 `icon_check / icon_cross / dot` 矢量指示器；chip 字体使用全局正文常量。
- `src/ui/mini.rs`：重做 CPU/GPU 三行紧凑卡片；顶部按钮幽灵化；进度条独立留白；底部电源快切保留唯一橙色强调。
- `src/ui/curve.rs`：绘图区安全内边距（左38/右48/上20/下24）；去掉节点常驻长标签；新增顶部“现在温度”胶囊、悬停/拖动/微调/选中节点气泡、节点拖动（仅改 UI 暂存值，Apply 后才走原写队列）；操作按钮统一 28px 高并右对齐。
- `src/ui/dash.rs`：曲线/显卡分段页签高度收紧到 28px；标题使用统一字号常量。
- `src/ui/main_win.rs`：顶部导航改单条紧凑分段式；矢量最小化/关闭图标；底栏改矢量状态点 + 简短结果词（新增 `short_status` 映射）；展开日志保留完整历史。
- `src/ui/rgb.rs`：删除“镜像 □/✓/≠”指示；协议细节收进 Hover Tooltip；主画布只保留“灯效无软件读回，请以实机键盘为准”；硬件摘要 + 一键复制配置移到右下角；按钮统一 28–30px。
- `src/ui/system.rs`：右侧精简为紧凑开关（8 个）+ 外观深/浅选择 → 常显运维按钮条 + 紧凑状态行 → 极夜光名片；移除硬件摘要/复制按钮；PDH/NVML 状态改纯中文；左右两列底边 584 对齐。
- `src/ui/main_state.rs`：新增 `curve_selected` UI 状态；默认底栏状态词改“已就绪”。
- `src/ui/main_win.rs`（测试段）：修正 `--mock-stress-main` 的 `seg=3` 专项，使其真正显示风扇曲线并选中节点3气泡。
- `src/platform/hotkeys.rs`：仅注释把 `↔` 改为“或”（未改热键逻辑）。

未修改：`src/core/dchu.rs`、`protocol.rs`、`worker.rs`、`guard.rs`、`telemetry.rs`、`os.rs` 的硬件通道与守卫逻辑；未引入 WebView2；仍为单文件 exe。

## 二、关键实现

### 1. 去缺字形方块

- 全部 `✓ / ✕ / ≠ / ↔ / □` 从 UI 源码移除；对勾/叉号/状态点改用 `Canvas::icon_check / icon_cross / dot` 的 `line_segment` / `circle_filled` 绘制。
- 底栏 `short_status()` 把长消息映射为 `读回一致 / 灯效已下发 / 写入失败 / 已就绪 / 外观已切换` 等短结果词；完整文本保留在 Hover 与展开日志。
- 单测 `ui_sources_do_not_contain_uncovered_glyph_symbols` 扫描 `src/**/*.rs`，防止缺字形符号回归。

### 2. 小窗三行卡片

- 卡片固定 86px 高：
  - y+12：小色点 + muted 小标题 `CPU/GPU`；
  - y+32：`温度`/`占用` 11.5px muted 标签 + 22px 等宽大数值（定宽右对齐，主文本色）；
  - y+54：单行 `频率 xxxx MHz · 功耗 xx.x W · 风扇 xxxx RPM`（9.0/10.0px 等宽 muted）；
  - y+68：4px 进度条，与第三行留 8px 间距，距卡片底 14px。
- 顶部按钮改 `ghost_button`：常态 muted、hover 微亮底、激活态仅 2px 小圆点 + accent 文字；关闭按钮为矢量叉号。
- 底部电源快切保留唯一 `accent_orange` 高亮。
- 横排 520×176、竖排 300×320 及布局切换重定位逻辑保持。

### 3. 风扇曲线安全区与气泡

- 常量：`PLOT_LEFT_PAD=38 / RIGHT=48 / TOP=20 / BOTTOM=24`；`PX=501, PW=415, PY=380, PH=48`。
- 坐标轴只保留 25/50/75/100% 与 40/60/80/100°C。
- `现在 xx°C` 橙色胶囊固定在 `CHART_TOP+2` 顶部留白，水平随当前温度线钳制在绘图区内。
- 节点数值仅 `hover_node / dragged_node / curve_selected` 时显示气泡；`bubble_pos()` 自动避开顶部胶囊并钳制在绘图区。
- 节点2/3支持拖动，按 5°C / 5% 取整，仅更新 `MainState` 暂存值；仍由“应用”按钮经原 `WriteKind::Curve` 写队列提交，未改任何协议字节或看门狗。

### 4. 顶部导航与跨页减负

- 单条 `948×32` 分段导航容器，选中段微亮 `card_alt` + 底部 52×2px accent 指示条，纯文字居中无前缀符号。
- 硬件摘要 + 一键复制配置移至 `rgb.rs` 右下角卡片；系统页极夜光名片不再包含硬件信息。
- 运维工具取消折叠，固定常显并左→右排列。
- 外观保留“深色/浅色”两个分段按钮。

## 三、回归验证

```powershell
cargo check --all-targets
cargo test
target\release\clevohelper.exe --mock-stress --out artifacts\ui-refine\mini
target\release\clevohelper.exe --mock-stress-main --out artifacts\ui-refine\main
```

结果：

- `cargo check --all-targets`：0 警告。
- `cargo test`：**94 passed**（新增缺字形扫描、底栏短状态映射、曲线安全边距/气泡钳制等测试）。
- `--mock-stress`：**STRESS PASS (12 cases)** —— 横排/竖排 × 深浅主题 × 100/125/150% DPI，极值样本 100°C / 9999 RPM / 120.5W。
- `--mock-stress-main`：**STRESS PASS (36 cases)** —— 3 页签 × 深浅主题 × 100/125/150% DPI；`seg=3` 专项已修正为真实曲线页，含选中节点3气泡与现在 94°C 胶囊。
- 截图目录：`artifacts/ui-refine/mini/`（12 张）、`artifacts/ui-refine/main/`（36 张）；局部复核裁切在 `artifacts/ui-refine/crops/`。
- 实机运行：PID 12728，深色主题，工作集约 150 MB、私有内存约 155 MB，稳定；用户自定义曲线 `55°C/30% · 80°C/85%` 未被改动。

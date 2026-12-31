# 性能小窗竖排显示修复（2026-12-31 15:11）

修复后安装版本：6,423,040 字节，SHA-256 `AA63AC5B42D58F969C4EA97A131CA417A39D3E8AB686A9B1CF5A69B59FC59E70`
旧版本备份：`C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper-v2.2-vlayout-backup-20261231-150849.exe`（`C1A4496E…DF7DFAF1`）

## 根因

横排尺寸 520×176 逻辑像素，竖排尺寸 300×320 逻辑像素。点击“竖排”后 `MiniState.layout` 已切换为 `Column`，绘制代码也按竖排布局绘制，但**没有向原生窗口发送调整尺寸的命令**，窗口仍保持横排的 520×176，因此只显示上半部分 CPU 卡片，GPU、内存、状态行和底部按钮被裁掉。

## 修复

1. 在 `RuntimeApp` 的 mini deferred viewport 回调中新增 `mini_last_layout` 跟踪；检测到布局变化时：
   - 发送 `ViewportCommand::InnerSize(new_size)` 把窗口调整为新布局尺寸；
   - 同步更新缓存的 `ViewportBuilder` 的 `inner_size` / `position`，避免下一帧被旧尺寸覆盖；
   - 发送 `ViewportCommand::OuterPosition(new_pos)` 重新定位。
2. 新增 `mini::reposition_after_layout`：
   - 窗口中心在屏幕右半边时保持**右边缘**不动（右上角小窗切换后仍贴右边缘）；
   - 在左半边时保持左边缘不动；
   - 最后按新尺寸做屏幕越界钳制（例如底部横排切竖排会自动上移，避免底部超出屏幕）。
3. `--mini-only` 的 `MiniApp` 同步处理布局切换后的窗口尺寸与位置，保证诊断模式也正常。
4. 新增单测 `layout_switch_resizes_position_and_keeps_right_edge`，验证横→竖右边缘不变、竖→横恢复原位、左下角切竖排底部被钳制进屏幕。

## 实测（2560×1440 @150%）

| 操作 | 窗口物理尺寸 | 位置变化 |
| --- | --- | --- |
| 横排启动 | 780×264 | `(1639,181)-(2419,445)` |
| 点击“竖排” | **450×480**（300×320 逻辑） | `(1969,181)-(2419,661)`，右边缘 2419 保持不变 |
| 点击“横排” | 780×264 | 恢复 `(1639,181)-(2419,445)` |
| 再次竖排并重启应用 | **450×480** | 按保存位置正确启动 |

竖排内容实测全部可见且带标签：

- CPU：温度 / 占用 / 频率 / 功耗 / 风扇
- GPU：温度 / 占用 / 频率 / 功耗 / 风扇
- 内存：`内存 42% · 已用 13.2/31.8 GB`
- 状态：`电源 性能 · 风扇 自定义 · 电量 80%`
- 底部四个按钮：省电 / 安静 / 均衡 / 性能

## 验证

- `cargo check --all-targets`：0 警告。
- `cargo test`：**91 passed**。
- 当前运行：PID 17480，竖排小窗 450×480，工作集约 151 MB、私有内存约 157 MB，稳定无新崩溃。
- 安装文件、`dist\ClevoHelper.exe`、`target\release\clevohelper.exe` 哈希一致。

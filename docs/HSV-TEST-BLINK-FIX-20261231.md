# ClevoHelper v2.2.4：自定义取色卡顿与测试闪烁修复

最终安装版本：6,449,152 字节，SHA-256 `095B4FA257678481606CD345AF0E7AED7FA6E7FDE9CC9D660F5F8C41A0148138`
上一版备份：`C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper-v2.2.3-backup-20261231-190500.exe`（v2.2.3）

## 一、自定义模式改颜色不自动更换

### 根因
`rgb.rs` 的 HSV 色盘在拖动时每一帧都入队一次完整灯效写入：

- 静态模式一次约 130 帧 HID report，worker 每帧 sleep 1ms → 约 130ms；
- 随后还入队 `LedMirror`，worker 固定 sleep 200ms；
- 拖动 1 秒会入队约 60 次完整写入，需要 20 秒以上才能排空，导致颜色变化严重滞后、看起来“不自动更换”；
- 同时“测试闪烁”也被堵在长队列后面。

### 修复
- 拖动色盘时只更新界面预览（色块、HEX/RGB、指示点实时变化）；
- 仅在 `drag_stopped()`（松手）或 `clicked()`（单击）时写一次 HID 帧与镜像；
- 点击“自定义”色块时也会立即应用当前自定义 RGB（此前只改标记不入队）；
- 拖动结束后的颜色写入队列最多一次，约 350ms 内生效。

## 二、测试闪烁没有效果

### 根因
1. `led_test_reports()` 只发送 ClearColor + 全键白色帧，没有先设置亮度；当前若处于“暗”亮度（raw 2/10），白闪非常微弱，容易被认为没有效果；
2. HSV 拖动造成的写入积压会把测试闪烁命令堵住数秒甚至数十秒。

### 修复
- `led_test_reports()` 先发送亮度/速度帧 `[CC 09 10 05 00 00 00]`，临时拉满亮度（10/10）与中速，再发 ClearColor 与全键白帧；
- 2 秒后由 `RuntimeApp` 按用户当前设置重新下发模式/亮度/速度/颜色与镜像，恢复原效果；
- 配合上面的 HSV 队列修复，测试闪烁不再被拖动写入堵住。

## 三、回归结果

- `cargo check --all-targets`：0 警告
- `cargo test`：**99 passed, 5 ignored**（5 项真机忽略测试此前全部通过）
- `--mock-stress-main`：**36/36 PASS**
- `--mock-stress`：**12/12 PASS**
- 最终安装 exe 与 `dist\ClevoHelper.exe`、`target\release\clevohelper.exe` 三处 SHA-256 一致。

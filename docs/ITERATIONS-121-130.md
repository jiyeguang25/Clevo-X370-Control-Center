# ClevoHelper v2.0 第 121–130 轮（百轮专项第八组）

> 承接 [ITERATIONS-111-120.md](ITERATIONS-111-120.md)。本组目标：性能与资源占用。
> 每轮零警告编译；组末 `cargo test`（69 项全绿）+ Phase 1/2/3 全量静态审计。

| 轮次 | 方向 | 落地 |
|---|---|---|
| 121 | 性能 | HSV 色盘纹理按 Context 缓存，避免每帧重建 152×152 ColorImage 上传 GPU |
| 122 | 性能 | `app_icon_rgba` 用 `OnceLock` 缓存 ICO 解码，小窗每帧不再重复解码 |
| 123 | 性能 | `Smoother` 键由 `String` 改为 `&'static str`，消除每次采样堆分配 |
| 124 | 性能 | `Settings::save` 内容未变时跳过磁盘写入 + 单元测试 |
| 125 | 性能 | `MainState::log` 减少一次字符串克隆 |
| 126 | 测试 | 日志时间戳与最多 12 条截断行为单元测试 |
| 127 | 鲁棒 | 退出前补写小窗最终位置，避免 1s 节流丢失拖动结果 |
| 128 | 可维护 | 统一 `settings_path()`，消除 main/runtime/curve 四处路径硬编码 |
| 129 | 可维护 | `worker::settings_dir()` 由 `settings_path()` 派生 |
| 130 | 文档 | 本组全量审计闭环 |

## 组末审计
- `cargo test`：**69 passed / 0 failed**
- `cargo build --release`：**0 警告 0 错误**，6,127,616 B
- Phase 1/2/3：全绿（48 组极值截图 0 重叠 / 0 裁切 / 0 文本溢出）
- 未覆盖安装、未跑真机写入。

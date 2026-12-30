# ClevoHelper v2.0 第 61–70 轮（百轮专项第二组）

> 承接 [ITERATIONS-51-60.md](ITERATIONS-51-60.md)。本组目标：设置兼容与状态机一致性。
> 每轮零警告编译；组末 `cargo test`（40 项全绿）+ Phase 1/2/3 全量静态审计。

| 轮次 | 方向 | 落地 |
|---|---|---|
| 61 | 兼容 | 导出/导入改为经强类型 `Settings` 规范化；剥离 `ExportVersion/ExportedBy` 元数据，杜绝污染 settings.json；新增 `Settings::to_canonical_string()` |
| 62 | 加固 | `canonicalize_import` 顶层对象校验；新增 2 项导入规范化/非法类型测试 |
| 63 | 状态机 | 曲线确认时刻独立记录 `curve_confirmed_at`，不被后续其它写覆盖导致编辑锁卡死 |
| 64 | 可测试 | 曲线确认抽为 `MainState::confirm_curve_write`，新增时间戳顺序测试 |
| 65 | 状态机 | 「应用」曲线同时持久化 `FanCurve`，与「另存」共用 `persist_fan_curve` |
| 66 | 测试 | `FanCurve` PascalCase 往返测试 |
| 67 | 测试 | `from_settings` 非法曲线节点钳制测试 |
| 68 | 兼容 | `Settings::load` 增加大小写重复键检测，损坏的回滚文件不再静默加载 |
| 69 | 兼容 | 导入同样拦截大小写重复键（PowerShell ConvertFrom-Json 兼容性） |
| 70 | 测试 | `from_settings` 全开关恢复覆盖测试 |

## 组末审计
- `cargo test`：**40 passed / 0 failed**
- `cargo build --release`：**0 警告 0 错误**，6,122,496 B
- Phase 1/2/3：全绿（48 组极值截图 0 重叠 / 0 裁切 / 0 文本溢出）
- 未覆盖安装、未跑真机写入。

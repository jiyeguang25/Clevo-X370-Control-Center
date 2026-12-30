# ClevoHelper v2.0 第 71–80 轮（百轮专项第三组）

> 承接 [ITERATIONS-61-70.md](ITERATIONS-61-70.md)。本组目标：遥测与采样鲁棒性。
> 每轮零警告编译；组末 `cargo test`（44 项全绿）+ Phase 1/2/3 全量静态审计。

| 轮次 | 方向 | 落地 |
|---|---|---|
| 71 | 鲁棒 | PDH `double_of` 过滤非有限值；利用率/功耗允许合法 0 值并加物理上限 |
| 72 | 鲁棒 | PDH 连续 5 次采样失败自动重建 query（旧 query 自动关闭） |
| 73 | 内存 | NVML 初始化失败不再泄漏 DLL，且 `get_handle` 失败时调用 `nvmlShutdown` |
| 74 | 鲁棒 | GPU 采样统一经 `sane_gpu_sample` 范围护栏 + 单元测试 |
| 75 | 鲁棒 | EC 温度字节 >125°C 判为传感器异常，显示 `--` + 单元测试 |
| 76 | 性能 | 遥测异常时采样线程退避 1s→2s，降低驱动压力 |
| 77 | 诊断 | EC block 12 读取失败时设置 `snap.err` |
| 78 | UI | 系统页遥测状态显示 `EC!` 异常提示与原因 Tooltip |
| 79 | 测试 | `TelemetrySnapshot` 默认/极值样本有限性测试 |
| 80 | 可测试 | 续航格式化抽为 `format_remaining` + 单元测试 |

## 组末审计
- `cargo test`：**44 passed / 0 failed**
- `cargo build --release`：**0 警告 0 错误**，6,124,032 B
- Phase 1/2/3：全绿（48 组极值截图 0 重叠 / 0 裁切 / 0 文本溢出）
- 未覆盖安装、未跑真机写入。

# ClevoHelper v2.0 第 131–140 轮（百轮专项第九组）

> 承接 [ITERATIONS-121-130.md](ITERATIONS-121-130.md)。本组目标：CLI/诊断/发布检查。
> 每轮零警告编译；组末 `cargo test`（69 项全绿）+ Phase 1/2/3 全量静态审计 + 只读 `--self-test`/`--smoke` 实跑。

| 轮次 | 方向 | 落地 |
|---|---|---|
| 131 | 隐私 | CLI `GUARD serial` 掩码输出，不再完整打印真实 SN |
| 132 | 自检 | 修正 `--self-test` 死区断言为两样本真实测试 |
| 133 | 清理 | 移除 `--dump-snapshot` 中未使用的 `shared`/`stop` |
| 134 | 自检 | `--self-test` 增加曲线帧、占空比往返、脱敏 3 项纯函数检查 |
| 135 | 验证 | 实跑只读 `--self-test`（EXIT=0，9 项 PASS），发现 `GUARD reason` 仍含完整 SN |
| 136 | 隐私 | `GUARD reason` 同样脱敏，复测确认无完整序列号泄露 |
| 137 | 文档 | 更新发布清单：Phase 3 36 组、托盘风扇/热键 Ctrl+Alt+1~5、百轮专项状态 |
| 138 | 文档 | 发布清单新增「百轮修正专项状态」节，说明安装版未覆盖 |
| 139 | CLI | `--smoke` 按实际初始化结果判定 PASS/FAIL，不再无条件通过；实跑 EXIT=0 |
| 140 | 文档 | CLI 用法补充 `--dump-snapshot`；本组全量审计闭环 |

## 组末审计
- `cargo test`：**69 passed / 0 failed**
- `cargo build --release`：**0 警告 0 错误**，6,128,640 B
- `--self-test` / `--smoke`：EXIT=0，序列号脱敏生效
- Phase 1/2/3：全绿（48 组极值截图 0 重叠 / 0 裁切 / 0 文本溢出）
- 未覆盖安装、未跑真机写入。

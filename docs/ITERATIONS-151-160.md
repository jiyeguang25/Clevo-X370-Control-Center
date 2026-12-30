# ClevoHelper v2.0 第 151–160 轮自主迭代记录

> 承接 [ITERATIONS-141-150.md](ITERATIONS-141-150.md)。累计 160 轮，仍归属公开版本 **v2.0**。
> 每轮零警告编译；组末 `cargo test`（71 项全绿）+ Phase 1/2/3 全量静态审计。
> 全程保持机型守卫、串行写队列、读回校验与 0 重叠/0 裁切/0 文本溢出红线；**不覆盖安装、不跑真机写入**。

| 轮次 | 方向 | 落地 |
|---|---|---|
| 151 | 诊断 | 诊断包附带电源/风扇/充电/主题/开关状态摘要（经 `redact_text` 全脱敏） |
| 152 | CLI | 未知参数与 `--apply` 脱离 `--functional-test` 的危险组合给出 WARN；输出放在 `attach_cli()` 之后避免被清空 |
| 153 | UI | 状态日志展开区新增「清空」按钮并写入反馈日志 |
| 154 | CLI | `--dump-snapshot` JSON 增加 `version` / `guard_allowed` / `guard_forced` 摘要 |
| 155 | 无障碍 | WCAG 校验扩展至 `good` / `bad` 状态色（深浅主题均 ≥3:1） |
| 156 | 性能 | 审计器重叠检测改 y 轴扫描线，减少 O(n²) 比较 |
| 157 | 安全 | 单实例互斥 `Drop` 显式 `ReleaseMutex` + `CloseHandle`，已存在时关闭重复句柄 |
| 158 | 可测试 | CLI 已知参数表抽为 `is_known_flag` 并加覆盖测试 |
| 159 | 文档 | `docs/VERSION-MAP.md` 增迭代轮次说明与安装版未覆盖提示 |
| 160 | 文档 | 本组全量回归与归档 |

## 组末审计
- `cargo check --all-targets`：**0 警告 0 错误**
- `cargo test`：**71 passed / 0 failed**
- `cargo build --release`：**0 警告 0 错误**，6,137,344 B
- `--self-test`：**EXIT=0**
- Phase 1/2/3：全绿（48 组极值截图 0 重叠 / 0 裁切 / 0 文本溢出）

## 校验和与本机状态
- `target\release\clevohelper.exe`：`58D038DFA8B67E81E2F3E36D7511222668A053597C8DFB0FDE771DA6F9DC895B`
- 已安装 `%LOCALAPPDATA%\ClevoHelper\ClevoHelper.exe`：`0913E6431D4A237916C2E10808B638CC66323F2A1AA667590E1155555F9E90EC`（6,017,024 B，**未覆盖**）
- v1.5 回滚文件 `dist\ClevoHelper-v1.5-backup.exe` 完整保留。

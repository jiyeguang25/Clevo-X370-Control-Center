# ClevoHelper v2.0 第 171–180 轮自主迭代记录

> 承接 [ITERATIONS-161-170.md](ITERATIONS-161-170.md)。累计 180 轮，仍归属公开版本 **v2.0**。
> 每轮零警告编译；组末 `cargo test`（78 项全绿）+ Phase 1/2/3 全量静态审计。
> 全程保持机型守卫、串行写队列、读回校验与 0 重叠/0 裁切/0 文本溢出红线；**不覆盖安装、不跑真机写入**。

| 轮次 | 方向 | 落地 |
|---|---|---|
| 171 | 诊断 | 诊断包附带 PDH/NVML 与电池健康摘要 |
| 172 | UI | 标题栏温控在 EC 异常时转橙并同步 Tooltip |
| 173 | 写队列 | 连续失败 3 次在结果消息中提示驱动/权限检查 |
| 174 | 安全 | 自动规则条件/阈值/动作白名单校验 + 单元测试 |
| 175 | UI | 小窗标题栏圆点随遥测降级转橙并提示 |
| 176 | 性能 | 小窗 `ViewportBuilder` 缓存复用，关闭时清理缓存 |
| 177 | 安全 | 配置导入改原子写（临时文件 + 备份恢复），防半写损坏 |
| 178 | 可测试 | 规范 JSON 无大小写重复键单元测试 |
| 179 | 文档 | `VERSION-MAP.md` 与 `RUST-RELEASE-CHECKLIST.md` 同步 171–180 状态 |
| 180 | 文档 | 本组全量回归与归档 |

## 组末审计
- `cargo check --all-targets`：**0 警告 0 错误**
- `cargo test`：**78 passed / 0 failed**
- `cargo build --release`：**0 警告 0 错误**，6,143,488 B
- `--self-test`：**EXIT=0**
- Phase 1/2/3：全绿（48 组极值截图 0 重叠 / 0 裁切 / 0 文本溢出）

## 校验和与本机状态
- `target\release\clevohelper.exe`：`B5A774196FC70E4284D4C99D38B1618B41B8A30A01333251C6FD9899DD384945`
- 已安装 `%LOCALAPPDATA%\ClevoHelper\ClevoHelper.exe`：`0913E6431D4A237916C2E10808B638CC66323F2A1AA667590E1155555F9E90EC`（6,017,024 B，**未覆盖**）
- v1.5 回滚文件 `dist\ClevoHelper-v1.5-backup.exe` 完整保留。

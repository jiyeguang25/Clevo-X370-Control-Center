# ClevoHelper v2.0 第 161–170 轮自主迭代记录

> 承接 [ITERATIONS-151-160.md](ITERATIONS-151-160.md)。累计 170 轮，仍归属公开版本 **v2.0**。
> 每轮零警告编译；组末 `cargo test`（75 项全绿）+ Phase 1/2/3 全量静态审计。
> 全程保持机型守卫、串行写队列、读回校验与 0 重叠/0 裁切/0 文本溢出红线；**不覆盖安装、不跑真机写入**。

| 轮次 | 方向 | 落地 |
|---|---|---|
| 161 | 遥测 | `TelemetrySnapshot` 新增 `pdh_ok` / `nvml_ok` 真实源可用状态，系统页随之联动 |
| 162 | UI | 状态胶囊新增「遥测降级」徽标与原因 Tooltip |
| 163 | 日志 | 连续相同日志去重，避免刷屏挤掉上下文 + 单元测试 |
| 164 | 兼容 | 导入配置校验 `ExportVersion` 主版本兼容性 + 单元测试 |
| 165 | 审计 | 曲线「现在 xx°C」标签与同步徽标几何避让单元测试 |
| 166 | 性能 | 采样线程按连续失败次数阶梯退避（1s → 2s → 4s） |
| 167 | 安全 | UI 操作日志统一脱敏；**修复 `redact_text` 邮箱替换时重复前缀的真实 bug** |
| 168 | 测试 | 邮箱脱敏回归测试，锁定不重复前缀 |
| 169 | 文档 | `VERSION-MAP.md` 与 `RUST-RELEASE-CHECKLIST.md` 同步 161–170 状态 |
| 170 | 文档 | 本组全量回归与归档 |

## 组末审计
- `cargo check --all-targets`：**0 警告 0 错误**
- `cargo test`：**75 passed / 0 failed**
- `cargo build --release`：**0 警告 0 错误**，6,138,880 B
- `--self-test`：**EXIT=0**
- Phase 1/2/3：全绿（48 组极值截图 0 重叠 / 0 裁切 / 0 文本溢出）

## 校验和与本机状态
- `target\release\clevohelper.exe`：`D749833624D5FEF21AD2FB7F5D2291AF7222D269B81CE5B301A8D8CBE55F1D99`
- 已安装 `%LOCALAPPDATA%\ClevoHelper\ClevoHelper.exe`：`0913E6431D4A237916C2E10808B638CC66323F2A1AA667590E1155555F9E90EC`（6,017,024 B，**未覆盖**）
- v1.5 回滚文件 `dist\ClevoHelper-v1.5-backup.exe` 完整保留。

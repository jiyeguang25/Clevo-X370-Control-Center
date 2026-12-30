# ClevoHelper v2.0 持续缺陷收敛审计（第 191 轮起）

> 本轮不设固定轮数：按「发现真实缺陷 → 修复 → 验证」推进，直到一轮完整审计找不出实质可修问题。
> 全程保持机型守卫、串行写队列、读回校验与 0 重叠/0 裁切/0 文本溢出红线；**不覆盖安装、不跑真机写入**。

## 本轮发现的真实缺陷与修复

| # | 文件 | 缺陷 | 修复 |
|---|---|---|---|
| 1 | `core/selftest.rs` | 真机验收「还原曲线」用硬编码 `build_curve_frame(61,41,88,59)`，而启动时读回的 `orig_t2..orig_d3` 被 `let _ =` 丢弃，**无法真正还原用户原曲线** | 按原始读回 T/D 重建还原帧；原始节点非法时 WARN 跳过 |
| 2 | `core/selftest.rs` | `b13[16..23]`、`p1[1]`、`p4[5]`、`read_app_settings(...)[0]` 直接索引，缓冲过短会 panic | 统一安全取值 `at()` 并在写入前校验缓冲长度 |
| 3 | `core/selftest.rs` | 电源/风扇/显卡模式原始值越界时提交会触发新白名单拒绝；亮度不可读时 `unwrap_or(50)` 会盲目写入 50% | 越界跳过并 WARN；亮度不可读跳过写入测试 |
| 4 | `ui/main_state.rs` | `led_config()` 把 `led_swatch == -2`（自定义色）也判为 `rainbow=true`，重启后自定义色退化为彩虹 | 改 `rainbow: self.led_swatch == -1`，并加往返测试 |
| 5 | `core/os.rs` | `redact_text` 邮箱替换时重复追加前缀，导致邮箱本地部分出现在脱敏结果中 | 改 `masked.truncate(start)`，并加回归测试 |
| 6 | `ui/rgb.rs` | HSV 色盘同一矩形上两次 `interact`（不同 ID），后者抢占点击导致拖拽取色可能失效 | 合并为单次 `interact(click \| drag)` |
| 7 | `core/os.rs` | `set_clipboard_text` 全局内存锁定/设置失败时未 `GlobalFree`，泄漏 HGLOBAL | 失败路径释放内存，成功时由系统接管 |
| 8 | `main.rs` | `--guard` 在用法中声明但无分支，会继续启动 GUI | 新增只读 `--guard` 分支，输出 `GUARD-CHECK PASS/BLOCKED` 并退出 |
| 9 | `main.rs` | `find_dchu_dll` 在 `LOCALAPPDATA` 为空时把 DLL 释放到相对目录 | 要求 `LOCALAPPDATA` 非空，否则返回 None |
| 10 | `core/protocol.rs` | `fan_raw_to_rpm` 对异常小原始字节产生百万 RPM 假读数 | 钳制到 30000 RPM 并加测试 |
| 11 | `core/worker.rs` | 曲线失败回退 EC Auto 时忽略回退结果却宣称「已交回」 | 文案改为「已尝试交回，如未恢复请手动切回自动」 |
| 12 | `ui/stress.rs` / `ui/main_win.rs` | 压力父进程 `expect` 启动子进程失败会 panic；`--scale` 未钳制可产生 0/NaN DPI | 改为 FAIL 报告与 0.5..=3.0 钳制；压力样本路径去真实用户名 |
| 13 | `ui/system.rs` | 日志路径 Tooltip 硬编码真实用户目录 | 改为由 `LOCALAPPDATA` 动态生成 |

## 最终审计结论
- `cargo check --all-targets`：**0 警告 0 错误**
- `cargo test`：**83 passed / 0 failed**
- Phase 1/2/3：全绿（48 组极值截图 0 重叠 / 0 裁切 / 0 文本溢出）
- 只读 CLI：`--guard`、`--self-test`、`--smoke` 均 `EXIT=0`
- 全量扫描 `TODO/FIXME/todo!/unimplemented!/panic!`：**0 命中**；`unwrap/expect` 仅剩测试断言、静态结构与受控 GUI 工具初始化
- 产物 `6,146,560 B`，SHA-256 `1683D37CD98E497615EC566B3CDB528434F351EE64B2F80CCF14A1CD6AB9AFF5`
- 已安装版 `0913E643…0EC`（6,017,024 B）与 v1.5 回滚文件均未覆盖

**收尾判断**：本轮完整审计后，静态可发现的实质缺陷已全部收敛；剩余需验证项只能在用户确认后通过真机安装与 `--functional-test --apply` 交互式验证，不在本会话自行执行。

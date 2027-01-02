# ClevoHelper v2.2.8：风扇曲线“写入失败”根因与修复

最终安装版本：6,452,736 字节，SHA-256 `571EAF198AF7090EFACF1901250BCB73E97A429290C51FA6662E378C7FE1810F`
上一版备份：`C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper-v2.2.7-backup-20270102-131125.exe`（v2.2.7）

## 一、现象

点击风扇曲线预设（静音 / 均衡 / 满载）后点「应用」，底栏显示红色「写入失败」，EC 风扇模式回到 `0=Auto`；界面节点数值已更新、`settings.json` 的 `FanCurve` 也已保存，但曲线不生效。

## 二、真机诊断证据

按 UI 顺序执行静音预设（55°C/30% · 85°C/45%）的写入，失败信息为：

```
曲线写回读回不一致，已尝试交回 EC Auto（如未恢复请手动切回自动）
```

同时读回 EC 运行时表（block 13，CPU 风扇组 16..24）：

```
[40, 71, 55, 77, 85, 115, 100, 255]
 T1 D1  T2 D2  T3  D3  T4  D4
```

与写入帧逐项一致：

- T1=40°C、D1=71（28%）
- T2=55°C、D2=77（30%）
- T3=85°C、D3=115（45%）
- T4=100°C、D4=255（100%）

也就是说 block 14 写入成功、模式 6 切换成功（`set_data rc=121`、`write_app rc=1`、`write_wmi_mode(6)=Ok(true)`），EC 实际已锁存了新曲线，只是软件的读回校验判错了。

## 三、根因

`build_curve_frame()` 构造的 256 字节 block-14 帧只携带可调的 T2/D2、T3/D3（偏移 2..6）；T1/D1=40°C/28% 由 EC 固定，不写入帧，因此 `frame[0]`、`frame[1]` 恒为 0。

但 `worker.rs` 的曲线读回校验写成了：

```rust
b13[16] == cmd.frame[0]  // 注释写的是 T1 40，实际 frame[0] 恒为 0
```

`b13[16]` 是 EC 返回的真实 T1=40，与 0 永不相等，所以**任何曲线写入都会必然判定“读回不一致”**，随后按安全兜底交回 EC Auto。曲线实际已写进 EC 运行时表，只是模式被切回自动，用户看到的就是“写入失败、曲线不生效”。

## 四、修复

- 新增 `protocol::curve_readback_matches(b13, frame)`：T1/D1 与 EC 固定值 `40` / `duty_pct_to_raw(28)` 比较，T2/D2、T3/D3 与帧偏移 2..6 比较，并校验缓冲区长度。
- `worker.rs` 改用该函数；读回首次等待 450ms（v6.1 实测锁存时间），未匹配时最多再重试 7 次 × 100ms，避免 EC 锁存稍慢造成误报。
- 保留“读回不一致 → 交回 EC Auto”的失败回退与全零帧防呆；不镜像 page 4，只写 CPU 风扇组 T2/D2、T3/D3，与原厂/v6.1 协议一致。
- 新增单元测试 `curve_readback_uses_ec_fixed_t1_not_frame_zero`（真实读回样本通过、T2/D3 篡改与截断缓冲区拒绝）。
- 顺手修复底栏「展开」按钮：原来 chip 之后又注册了一个同矩形的 `Sense::hover()` 交互层，抢走了点击，导致失败日志无法展开。新增 `Canvas::chip_tip`，把提示挂在同一个点击响应上，删除遮挡的悬停层。

## 五、真机验证

`real_fan_curve_diagnostic`（真机、实际写入静音曲线并读回，结束恢复 Auto）：

```
orig fan_mode(page4[5])=0 block13[16..24]=[40, 71, 55, 77, 85, 115, 100, 255]
raw set_data(121, [6,0,0,1]) rc=Ok(121)
raw write_app(4,5,[6]) rc=Ok(1) readback=[6]
write_wmi_mode(sub=1,value=6,page=4,off=5)=Ok(true) readback=[6]
curve last=Some((true, "曲线「diag-silent」写入并读回一致（节点2 55°C/30%，节点3 85°C/45%）"))
after curve: fan_mode=[6] block13[16..24]=[40, 71, 55, 77, 85, 115, 100, 255]
restore last=Some((true, "风扇模式 → diag-restore（AppSettings 读回一致）")) fan_mode=[0]
```

- `cargo test`：**104 passed, 10 ignored**
- `cargo check --all-targets`：0 警告
- `--mock-stress-main`：**36/36 PASS**；`--mock-stress`：**12/12 PASS**
- 安装 exe、`dist\ClevoHelper.exe`、`target\release\clevohelper.exe` 三处 SHA-256 一致。
- 当前 EC 风扇模式保持为诊断前的 `0=Auto`，运行时表保留静音曲线数值（Auto 模式不执行自定义曲线）；设置中的曲线仍为用户的静音预设（55/30/85/45），在界面点一次「应用」即可切到自定义模式生效。

## 六、说明

- v2.2.7 修复的是电源档位/小窗电源按钮问题；本次用户反馈实际指的是风扇曲线，故单独发布 v2.2.8。
- 真机 Worker 诊断测试已覆盖从 `WriteKind::Curve` 到 EC 读回的完整写入路径；由于系统级鼠标输入审批超时，未在运行中的主窗完成自动点击回放，界面操作路径与 v2.2.7 相同（点击应用会持久化设置并入队 `WriteKind::Curve`，此路径在用户反馈时已实际触发并留下失败日志）。

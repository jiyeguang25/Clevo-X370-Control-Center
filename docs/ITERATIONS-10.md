# ClevoHelper v2.0 十轮自主迭代记录

> 目标：每轮发现并落地至少一项功能或 UI 优化，零警告编译 + Phase 1/2/3 静态审计全绿，
> 全程保持机型守卫、串行写队列、读回校验与 0 截断/0 叠字红线；**不覆盖安装、不跑真机写入**。

## 迭代清单

| 轮次 | commit | 方向 | 具体改动 |
|---|---|---|---|
| 1 | `c75c2e0` | 功能 | 托盘小窗关闭后可重复唤出；系统页「全局热键」开关真正安装/卸载 `WH_KEYBOARD_LL` 并反馈 |
| 2 | `670fc08` | UI | 页签几何图标 + 激活指示条；标题栏 CPU/GPU 彩色温控与完整型号 Tooltip |
| 3 | `508bfbc` | 功能 | 风扇曲线「编辑中·未应用」徽标；应用失败解除编辑锁；「另存」持久化到 `settings.json` 的 `FanCurve` |
| 4 | `f4dae65` | UI | HSV 取色盘实时 H/S 读数，与左侧预设色/「自定义」双向联动预览 |
| 5 | `a7b714e` | 功能 | 充电「自定义」模式高亮保持，阈值点击联动自定义状态 |
| 6 | `f62bdfb` | 功能 | 系统页「外观」切深浅主题、「监控小窗」显隐、「自动规则」接 Watcher 引擎 |
| 7 | `bbe89c5` | 功能 | 恢复小窗标题栏 `StartDrag` 拖动；透明度/置顶仅在变化时调用分层窗口 API |
| 8 | `f763389` | 功能 | PDH/NVML 缺失时显示 `--` 而非伪造 `0`，等宽数字不跳动 |
| 9 | `064f32a` | 安全 | 诊断包脱敏加固：序列格式 `NKX370SN…`、邮箱、`C:\Users\…` 模式兜底 |
| 10 | 本轮 | 文档 | 汇总 10 轮记录、验证闭环与本机安装/源码版本状态 |

## 验证闭环

```powershell
$root = 'C:\Users\yeguang\DSH\ClevoHelper'
$env:PATH = 'C:\msys64\mingw64\bin;' + $env:PATH
cargo build --release --manifest-path "$root\Cargo.toml"   # 0 警告 0 错误
powershell -File "$root\tools\phase1-rust-verify.ps1"      # B13/APP2 与 PowerShell 逐字节一致
powershell -File "$root\tools\phase2-rust-verify.ps1"      # 小窗 12 组 100/125/150% DPI 截图审计
powershell -File "$root\tools\phase3-rust-verify.ps1"      # 主窗 30 组 100/125/150% DPI 截图审计
```

10 轮结束时：`phase1/2/3` 全部 PASS，42 组极值截图 **0 重叠 / 0 裁切 / 0 文本溢出**，
`target\release\clevohelper.exe` 约 **6.09 MB**（5–15 MB 目标内）。

## 本机版本状态（重要）

- **已安装运行**：`%LOCALAPPDATA%\ClevoHelper\ClevoHelper.exe` 与 `dist\ClevoHelper.exe`
  仍为 **19:50 稳定版 v2.0（6,017,024 B）**，未覆盖；
- **源码/target**：包含 10 轮迭代的新构建，仅在版本库与 `target`，等待用户确认稳定后再分步安装；
- 旧版回滚核心 `dist\ClevoHelper-v1.5-backup.exe` 与 `%LOCALAPPDATA%\ClevoHelper\app\` 完整保留。

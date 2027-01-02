# ClevoHelper 版本号映射

为避免公开版本与本地迭代代号混用，统一约定如下：

| 公开版本 | 内部代号 / 分支 | 技术栈 | 定位 |
|---|---|---|---|
| v1.0 | v1.0 | PowerShell + WPF | 首个公开版 |
| v1.1 | v1.1 | PowerShell + WPF | 我的配置：改一次存一次、开机注入键盘灯 |
| v1.2 | v1.2 | PowerShell + WPF | 启动器不再依赖 WMI |
| v1.3 | v1.3 | PowerShell + WPF | 文档修订 |
| v1.4 | v1.4 | PowerShell + WPF | 七页版式与电池报告收尾（GitHub `main` 原 HEAD） |
| **v1.5** | **v6.0 / v6.1** | PowerShell + WPF | 三页签、深浅主题、真机协议全面校准；**回滚基线** |
| **v2.0** | **Rust v7.0 / v7.1** | Rust + `eframe/egui` | Rust 重写单文件版（19:50 稳定基线，备份为 `ClevoHelper-v2.0-backup.exe`） |
| **v2.1** | **Rust v2.1** | Rust + `eframe/egui` | 190+ 轮迭代与持续缺陷收敛版（备份 `ClevoHelper-v2.1-backup.exe`） |
| **v2.2** | **Rust v2.2** | Rust + `eframe/egui` | 内存暴涨/图标/小窗/UI 视觉精修与多 DPI 极值审计版 |
| **v2.2.1** | **Rust v2.2.1** | Rust + `eframe/egui` | 修复主面板收进托盘后托盘菜单无人响应；消除隐藏时根视口空转占满单核 |
| **v2.2.2** | **Rust v2.2.2** | Rust + `eframe/egui` | 修复灯效注入（HIDP_STATUS_SUCCESS）、亮度滑杆回弹、电池健康重试；恢复电池报告生成/打开 |
| **v2.2.3** | **Rust v2.2.3** | Rust + `eframe/egui` | 修复灯效方向按钮下发与持久化，方向仅在波动模式显示；修正自定义纯色被误判彩虹 |
| **v2.2.4** | **Rust v2.2.4** | Rust + `eframe/egui` | HSV 拖动改为松手/单击写入并支持自定义色块即时应用；测试闪烁先临时拉满亮度再还原 |
| **v2.2.5** | **Rust v2.2.5** | Rust + `eframe/egui` | 新增“自启显示主窗”开关（默认托盘启动）；“关闭时收进托盘”与“托盘速览”文案/Tooltip 澄清；9 开关布局 |
| **v2.2.6** | **Rust v2.2.6** | Rust + `eframe/egui` | GPU 模式去二次映射、当前生效/暂存分离；小窗 EC 状态标注；数字键盘等设备状态实时读回并稳定保持 |
| **v2.2.7** | **Rust v2.2.7** | Rust + `eframe/egui` | 小窗电源按钮接线；电源计划显式 GUID；电源写入读回重试与失败合并；托盘电源同步 Windows 计划 |
| **v2.2.8** | **Rust v2.2.8** | Rust + `eframe/egui` | 当前交付版：修复风扇曲线读回校验误比较 `frame[0]` 导致必然“写入失败”；读回重试；修复底栏“展开”点击被悬停层遮挡 |

## 阅读历史文档的规则

- `开发笔记.md`、`使用说明.md` 正文、`docs/V6.1-IMPROVEMENT-PLAN.md`、`review-v6.1/`：
  其中的「v6.1」= 公开 **v1.5**；协议与硬件事实在 v2.0 中继续有效。
- `docs/RUST-V7-REVIEW.md`、`docs/RUST-V7.1-REVIEW-AND-CHANGELOG.md`：
  其中的「v7.0 / v7.1」= 公开 **v2.0**；这是 Rust 重写期的内部里程碑代号。
- 源码 `Cargo.toml` / UI 徽标 / README / 发布清单统一使用**公开版本号**（当前 `2.2.8` / `v2.2.8`）。

## 回滚文件命名

- `dist\ClevoHelper.exe` → 公开 v2.2.8
- `dist\ClevoHelper-v1.5-backup.exe` → 公开 v1.5（原 `ClevoHelper-v6.1-backup.exe`）

## 迭代轮次说明
- 源码与 `target\release\clevohelper.exe` 已累计 190+ 轮自主迭代（第 151–160 轮见 `docs/ITERATIONS-151-160.md`，第 161–170 轮见 `docs/ITERATIONS-161-170.md`，第 171–180 轮见 `docs/ITERATIONS-171-180.md`，第 181–190 轮见 `docs/ITERATIONS-181-190.md`），当前公开版本 **v2.2.8**。
- 已安装运行的 `dist\ClevoHelper.exe` 与 `%LOCALAPPDATA%\ClevoHelper\ClevoHelper.exe` 已更新为 **v2.2.8**；v2.2.7、v2.2.6、v2.2.5、v2.2.4、v2.2.3、v2.2.2、v2.2.1、v2.2、v2.1 与 v2.0 备份分别在 `%LOCALAPPDATA%\ClevoHelper\ClevoHelper-v2.2.7-backup-20270102-131125.exe`、`ClevoHelper-v2.2.6-backup-20270102-124500.exe`、`ClevoHelper-v2.2.5-backup-20270102-123500.exe`、`ClevoHelper-v2.2.4-backup-20270101-124500.exe`、`ClevoHelper-v2.2.3-backup-20261231-190500.exe`、`ClevoHelper-v2.2.2-backup-20261231-184000.exe`、`ClevoHelper-v2.2.1-backup-20261231-183000.exe`、`ClevoHelper-v2.2-trayfix-backup-20261231-170431.exe`、`ClevoHelper-v2.1-backup.exe` 与 `ClevoHelper-v2.0-backup.exe`；v1.5 回滚文件保留在 `dist\ClevoHelper-v1.5-backup.exe`。

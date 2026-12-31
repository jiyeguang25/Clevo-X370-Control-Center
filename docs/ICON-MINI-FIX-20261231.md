# 图标缺失与监控小窗打不开修复记录

日期：2026-12-31 14:50（Asia/Shanghai）
修复后安装版本：6,420,992 字节，SHA-256 `D863815852A453CD8E61C85BBF0E6904C67B65593E3BCA5BCDCDFC164AF1273B`
旧版本备份：`C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper-v2.2-icon-mini-backup-20261231-144511.exe`（`DE71C820…6DE6E1B`）

## 一、为什么没有图标

1. **ICO 解码失败后静默退化为 1×1 透明图**
   - `Cargo.toml` 中 `image` 只启用了 `png` 特性，但 `src/ui/assets.rs` 用 `image::load_from_memory` 读取 `src/app.ico`。
   - 解码 ICO 失败后 `unwrap_or_else` 返回 `RgbaImage::new(1, 1)`，托盘、窗口、自绘标题栏全部拿到 1×1 透明像素，看起来就是“没有图标”。
   - 修复：`image` 启用 `ico` 特性（内部只依赖已有的 bmp/png，无需新增 crate）；兜底改为可见的 32×32 品牌紫圆点，避免再次静默透明。
   - 新增 `app_icon_rgba_sized(32/64)`：托盘用 32×32，窗口用 64×64，避免把 256×256 原图直接交给系统托盘。

2. **exe 本身没有嵌入图标资源**
   - 项目没有 `build.rs`，链接出的 exe 使用默认图标，资源管理器/快捷方式/任务栏按钮不会显示 `app.ico`。
   - 修复：新增 `build.rs`，调用 MSYS2 的 `windres` 把 `src/app.ico` 编成 COFF 资源对象，再通过 `cargo:rustc-link-arg` 链接进 exe。
   - 验证：`ExtractAssociatedIcon(exe)` 与 `app.ico` 的 48×48 位图逐点采样完全一致。

3. **托盘图标被 Windows 11 默认收进“隐藏的图标”**
   - 已把 `HKCU:\Control Panel\NotifyIconSettings\4285717297772540288` 的 `IsPromoted` 设为 1（针对已安装 exe），重启资源管理器或重新登录后生效；也可以点任务栏的“^”在溢出区找到并拖动出来。

## 二、为什么监控小窗打不开

1. **托盘菜单 ID 映射错误（主因）**
   - `muda` 的 `MenuItem::new/CheckMenuItem::new` 会自动生成内部数字 ID（`"1"`、`"2"`…），但旧代码用中文标题去匹配 `MenuEvent.id`：
     `"性能监控小窗" => TrayAction::ShowMini` 永远不会命中。
   - 结果：右键托盘里的“性能监控小窗”“显示主面板”“电源模式”“退出”等全部无效；再加上托盘图标透明，左键双击也无从点起。
   - 修复：所有菜单项改用 `with_id("show-mini"/"show-main"/"power-*"/"fan-max"/"gpu-*"/"repair-dchu"/"exit")`，`action_from_menu_id` 按显式 ID 映射，并补充回归测试确认中文标题与数字自动 ID 不再被当作有效 ID。
   - 同时托盘左键单击（Up）与双击都会唤出小窗，重复触发由 `handle_action` 幂等处理。

2. **小窗本身功能正常**
   - 用 `MiniWindow=1` 启动时，主程序会创建可见的 `ClevoHelper 性能监控` 第二窗口（约 520×176 逻辑像素）。
   - 主界面“电池与系统 → 监控小窗”开关可正常打开小窗；点小窗右上角“关闭”后，再点主界面开关也能重新创建小窗。

## 三、验证结果

- `cargo check --all-targets`：0 警告。
- `cargo test`：**87 passed**（新增 `embedded_ico_decodes_to_visible_rgba`、`sized_icon_has_requested_dimensions`，以及更新后的托盘 ID 映射测试）。
- 窗口图标：`WM_GETICON` 返回小图标 24×24、大图标 48×48，均包含品牌蓝 `87,176,255`；标题栏左侧 34×32 像素区域内检测到 211 个该蓝色像素。
- exe 图标：`EXE_ICON_MATCHES_APP_ICO=True`。
- 运行状态：主窗口 + 小窗同时打开，8 秒观察工作集 152.3–152.7 MB、私有内存稳定 158.4 MB、CPU 2.42→2.69 s，响应正常，无新 panic。
- 当前安装文件、`dist\ClevoHelper.exe`、`target\release\clevohelper.exe` 哈希一致：`D863815852A453CD8E61C85BBF0E6904C67B65593E3BCA5BCDCDFC164AF1273B`。

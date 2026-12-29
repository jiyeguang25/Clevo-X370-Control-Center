# ClevoHelper v5.3：移除 OSD、以托盘监控小窗为主 —— 改动清单与自检命令

> 提交：`ui: v5.3 移除 OSD 浮窗，改以托盘监控小窗为主`
> 目标机型：`COLORFUL X17 Pro Max`（Clevo X370SN），单文件 EXE，dot-source 共享作用域不变。

## 1. 文件改动清单

| 文件 | 操作 | 说明 |
|---|---|---|
| `src/panel-osd.ps1` | **删除** | OSD 浮窗、`ClevoHelper.V3.OsdNative` 覆盖层样式、`Show-Osd/Set-Osd/Close-Osd/Test-OsdVisible/Get-OsdState` 全部移除 |
| `src/diag-v3-osd-hotkeys.ps1` | **删除** | 由 `diag-v3-hotkeys.ps1` 取代 |
| `src/diag-v3-hotkeys.ps1` | 新增 | 只测 WH_KEYBOARD_LL 安装/卸载/防抖/绑定派发 + 热键唤出托盘小窗；断言 `panel-osd.ps1` 不存在、`OsdEnabled` 键不存在 |
| `src/ClevoHelper.ps1` | 修改 | `$script:Settings` 移除 `OsdEnabled/OsdDuration/OsdPos` 默认值与 JSON 加载；`$script:PanelModules` 移除 `panel-osd.ps1`；系统页移除「游戏 OSD」ToggleSwitch、`$names` 与点击处理器；`Initialize-V3OsdHotkeys` → `Initialize-V3Hotkeys`；`MiniDrawer` 默认改 `1`（托盘双击优先开小窗）；托盘右键新增「性能监控小窗」项，「显示主面板」重命名，电源模式点击后唤出小窗 |
| `src/build-exe.ps1` | 修改 | `$scripts` 移除 `panel-osd.ps1` |
| `src/panel-paint.ps1` | 修改 | 移除 `$n.OsdSw` 重画与 `$lw` 读回通过后的 `Show-Osd` 触发块 |
| `src/panel-hotkeys.ps1` | 修改 | 3 处 `Show-Osd` 改为 `Set-Status` + `Show-MiniWindow`；`Initialize-V3OsdHotkeys` → `Initialize-V3Hotkeys`，移除 `Initialize-OsdSettings`、`Close-Osd`、`OsdEnabled` 初始化与返回字段 |
| `src/panel-boost.ps1` | 修改 | `Invoke-V3Osd` → `Invoke-MiniNotify`（状态栏 + 托盘小窗），强冷开/关/看门狗超时 3 处调用同步改名 |
| `src/panel-watcher.ps1` | 修改 | `Invoke-WatcherOsd` → `Invoke-WatcherNotify`；动作类型 `'osd'` → `'notify'`（仍兼容旧 JSON 的 `'osd'` 可通过迁移，见下） |
| `src/panel-diagpack.ps1` | 修改 | `SettingsWhitelist` 与 `Import-Config` 移除 `OsdEnabled/OsdDuration/OsdPos` |
| `src/panel-selftest.ps1` | 修改 | `Get-ExpectedWiring` 移除 `OsdSw` |
| `src/panel-miniwindow.ps1` | 修改 | `Show-MiniWindow` 已加载时尊重「仅全屏」不强唤；打开时同步 `MiniWindow=1` 持久化；保留横排/竖排、置顶、透明度、仅全屏与快速切电源 |
| `src/panel-theme.ps1` | 修改 | 修复 `Apply-Theme 'dark'` 对无缓存记录元素误套浅色映射的问题（深浅主题同步仍生效） |
| `src/diag-tray-test.ps1` | 修改 | 适配「显示主面板」「性能监控小窗」菜单；新增托盘双击默认小窗、OSD 键/接线已移除、小窗横竖排/透明度/仅全屏 8 项断言 |
| `src/diag-v3-watcher-boost.ps1` | 修改 | mock `Show-Osd` 改为 `Invoke-MiniNotify` 走 `Set-Status` + `Show-MiniWindow`；`Type='osd'` → `'notify'` |
| `ClevoHelper\settings.json`、`%LOCALAPPDATA%\ClevoHelper\settings.json` | 修改 | 删除 `OsdPos/OsdEnabled/OsdDuration`，`MiniDrawer=1` |

## 2. 护栏不变

- `Request-Write` 唯一写请求槽、`$script:Sync.Pending` / `LastWrite` 读回校验
- `model-guard.ps1` 机型守卫（X370SN）
- 强冷 15 秒看门狗与退出/关闭还原
- 风扇曲线只写 block 14 节点 2/3 + block 13 读回 + 失败回 EC Auto
- 显卡模式 pre-boot 暂存不自动重启；键盘灯无软件读回提示
- 深浅主题切换（可视树画刷缓存与还原）

## 3. `settings.json` 兼容

- 旧配置中残留的 `OsdEnabled/OsdDuration/OsdPos` 会被启动加载与 `Import-Config` 白名单忽略，不会复现 OSD；已在两份现有 `settings.json` 中清理。
- 旧 Watcher 规则若含 `Type='osd'`，本次改为 `'notify'`；如需兼容旧规则，可在 `Invoke-WatcherAction` 的 `switch` 中加 `'osd' { ...; Invoke-WatcherNotify ... }` 别名分支（当前诊断已统一到 `'notify'`）。

## 4. 自检命令与通过标准

```powershell
# 1. 接线与作用域自检（应接 116 缺 0，托盘叶子 11，无 OsdEnabled 列）
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\ClevoHelper.ps1 -SelfTest

# 2. 全局热键与小窗反馈（ALL PASS，且断言 panel-osd.ps1 不存在）
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-v3-hotkeys.ps1

# 3. Watcher / 强冷看门狗（52 passed, 0 failed）
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-v3-watcher-boost.ps1

# 4. 托盘菜单与小窗全项（27/27 PASS）
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-tray-test.ps1

# 5. UI 几何体检（5 页 0 截断 / 0 遮挡 / 0 滚动裁切）
powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-ui-audit.ps1

# 6. 离屏渲染 5 页（150% DPI，1470x960）
foreach ($t in 'state','perf','kb','batt','sys') {
  powershell -STA -NoProfile -ExecutionPolicy Bypass -File .\src\diag-render-ui.ps1 -Tab $t
}

# 7. 单文件打包（34 脚本 + InsydeDCHU.dll + 18 驱动，无 panel-osd.ps1）
powershell -NoProfile -ExecutionPolicy Bypass -File .\src\build-exe.ps1
```

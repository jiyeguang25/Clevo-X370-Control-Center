
## 17. 电池报告「点击就关了」：一个不存在的函数名

用户报：电池页点「生成 ↗」看不了报告，**点一下面板就关了**。这条 bug 从 r15 加这个功能起就在，
一直没被发现——因为它是"点了没反应"和"面板消失"的混合体，而处理器一行日志都不写。

### 17.1 先量，把范围缩到最小

| 单独测什么 | 结果 |
| --- | --- |
| 直接跑 `powercfg /batteryreport /output <临时目录>` | **632 ms**、exit=0、49.6 KB 合法 HTML |
| `Start-Process` 把那份 HTML 交给系统默认程序 | Edge 打开「Battery report」，4 秒后仍在 |
| 面板生成的那份 `battery-report.html` | 时间停在 10:14:29，之后没变过 |

结论：生成没问题、打开也没问题，故障只在"面板里点一下"这条路上。而那条路上原来是这样：

```powershell
$n.BhReport.Add_MouseLeftButtonUp({
    Set-Status '正在生成电池报告…'      # ← 这个函数从来不存在
    $r = Update-BatteryReport
    ...
})
```

### 17.2 加埋点，一次点击就抓到真因

给处理器逐步写日志（`BHREPORT: click received` / `generated ok=… ms` / `opened via …` / `FAILED ->`），
重建部署后请用户点一次，日志立刻给出答案：

```
23:16:18.632  BHREPORT: click received
23:16:18.650  BHREPORT: FAILED -> The term 'Set-Status' is not recognized as the name of a
              cmdlet, function, script file, or operable program.
```

`Set-Status` 这个函数**项目里从来没有定义过**（状态栏一直是直接写
`$n.StatusText.Text = '…'`，颜色再补一行 `Get-Brush`）。更糟的是 `catch` 里又调了一次同名的它：

```powershell
} catch { Set-Status ('生成报告出错：' + $_.Exception.Message) }
```

第一行抛 → 进 catch → catch 里再抛同一个错 → **异常逃出事件处理器** → WPF 把它当未处理异常 →
面板进程直接结束。用户看到的"点一下就关了"，就是这一行拼写错误，跟 powercfg 和 Edge 毫无关系。

### 17.3 修法：补函数 + 加一条能抓住这类错的检查

1. `panel-core.ps1` 新增 `Set-Status`（`param([string]$Text, [string]$Color = '#FF98A1B3')`，
   内部写 `$n.StatusText.Text/Foreground`），7 处调用点不用改。
2. `panel-selftest.ps1` 新增 `Test-HandlerCommands`：把主文件解析成 AST，找出所有
   `Add_MouseLeftButtonUp / Add_Click / Add_ValueChanged …` 挂接，进它们的脚本块把命令名掏出来，
   逐个 `Get-Command`。自检里输出 `SELFTEST handler-cmds: 挂接=45 检查=84 缺=0`。

**这个检查器自己第一版是假通过的**：`$n.Btn.Add_MouseLeftButtonUp({...})` 是
`InvokeMemberExpressionAst`（方法调用），不是 `CommandAst`；按 `CommandAst` 找 `Add_*`
永远是 0 个，于是打出「检查=0 缺=0 PASS」。现在两件事都堵上：查询改用
`InvokeMemberExpressionAst`，并且**检查数为 0 一律算失败**（"探测器没工作"不等于"没问题"）。
验证时做了一次负向对照：把 `Set-Status` 全改成 `Set-StatusBogus`，检查器把 7 处
（2029/2032/2056/2057/2064/2067/2068 行）全部点名报出。

### 17.4 顺手加固的两处

- 两个链接（生成 / 删除）原来是纯 `TextBlock`，没有背景 → 可点区域只有字形本身。
  加 `Background="#01000000"` + `Padding="4,2"`，整个字框都能点。
- 打开报告不再只信系统文件关联：`shell` → `msedge --new-window file:///…` → `explorer /select`
  三级兜底，走哪级都写进日志。

### 17.5 验收记录

```
23:20:39.390  BHREPORT: click received
23:20:39.942  BHREPORT: generated ok=True 550ms path=…\battery-report.html err=
23:20:40.300  BHREPORT: opened via shell
```
报告 `49,317 B`、时间 23:20:40（真的重写了）；Edge 正常打开；面板仍在。
自检：`SELFTEST handler-cmds: 挂接=45 检查=84 缺=0`、`SELFTEST: done, closing`、无 FAIL。

### 17.6 这条 bug 的通用教训

- **事件处理器是"运行时才验证"的盲区**：函数名拼错、参数写错，语法检查全过、接线自检也全过
  （接线只查"有没有挂上"，不查"挂上的代码能不能跑"）。加 AST 的命令名解析检查，成本低、收益直接。
- **处理器里不要吞异常**：`catch` 里再调用一个可能同样不存在的东西，等于把错误升级成崩溃。
- **日志不是"给用户看的安慰"**：这里三行 `Write-Dbg` 就把一个存在了十几个版本的 bug 定位到行。
  凡"点了没反应"的处理器，第一步就该让它先说话。

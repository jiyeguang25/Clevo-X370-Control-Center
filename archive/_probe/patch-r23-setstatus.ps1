# r23：修真 bug —— Set-Status 这个函数从来没定义过
# 用户报「电池报告点击就关了」的根因找到了（日志里抓到）：
#   BHREPORT: click received
#   BHREPORT: FAILED -> The term 'Set-Status' is not recognized ...
# 处理器第一行就抛，catch 里又调了一次同一个不存在的名字 → 异常逃出处理器 →
# WPF 当未处理异常 → 面板进程消失。所以「点击就关了」不是 powercfg、不是浏览器，
# 是一个拼错的函数名。
# 本条补三件事：① 补上 Set-Status 这个状态栏助手；② 加一条自检，把「处理器里调了不存在的命令」
# 这类错误做成构建期能抓到；③ 保留 r22 的埋点。
$ErrorActionPreference = 'Stop'
$root = 'C:\Users\yeguang\DSH\ClevoHelper\src'
foreach ($f in 'panel-core.ps1', 'panel-selftest.ps1', 'ClevoHelper.ps1') {
    Copy-Item (Join-Path $root $f) (Join-Path $root ($f + '.bak-r23')) -Force
}

function Read-$($p) { [System.IO.File]::ReadAllText($p) }
function Must([string]$hay, [string]$needle, [string]$what) {
    if ($hay.IndexOf($needle) -lt 0) { throw "锚点缺失（$what）：$needle" }
}
function Save-Lf([string]$path, [string]$text) {
    [System.IO.File]::WriteAllText($path, $text.Replace("`n", "`r`n"), (New-Object System.Text.UTF8Encoding($true)))
}

# ---------- ① panel-core.ps1：补状态栏助手 ----------
$pc = Join-Path $root 'panel-core.ps1'
$t1 = [System.IO.File]::ReadAllText($pc).Replace("`r`n", "`n")
$anchor1 = 'function Save-Settings {'
Must $t1 $anchor1 'panel-core Save-Settings'
$helper = @'
# 状态栏写一句话（默认用"普通信息"的灰）。
# 为什么单独做一层：界面里改状态栏就是 $n.StatusText.Text，加颜色要再写一行 Get-Brush，
# 到处手写两边容易只改一半。更要紧的是——它的名字曾经被**凭空用过**：
# 电池页的「生成 ↗」处理器写了 Set-Status，可这个函数从来没定义过，每次点击第一行就抛
# CommandNotFoundException，catch 里又调了一次同一个名字，异常逃出处理器被 WPF 当未处理
# 异常，面板直接消失（用户原话「点一下就关了」）。所以现在既补上它，也用自检把
# 「处理器里调了不存在的命令」这类错误卡住（见 panel-selftest.ps1 的 Test-HandlerCommands）。
function Set-Status {
    param([string]$Text, [string]$Color = '#FF98A1B3')
    try {
        $n.StatusText.Text = $Text
        $n.StatusText.Foreground = Get-Brush $Color
    }
    catch { Write-Dbg ('Set-Status failed: ' + $_.Exception.Message) }
}

'@
$t1 = $t1.Replace($anchor1, $helper + $anchor1)
Save-Lf $pc $t1

# ---------- ② panel-selftest.ps1：处理器命令名检查 ----------
$ps1 = Join-Path $root 'panel-selftest.ps1'
$t2 = [System.IO.File]::ReadAllText($ps1).Replace("`r`n", "`n")
$func = @'

function Test-HandlerCommands {
    <#
    事件处理器里出现的命令名，必须真的存在。
    起因（真事故）：电池页「生成 ↗」的处理器第一行写 Set-Status —— 这个函数从来没定义过。
    每次点击都在第一行抛 CommandNotFoundException，catch 里又调一次同一个名字，异常逃出
    处理器，WPF 当未处理异常 → 面板进程消失。用户看到的是「点一下就关了」，而日志里
    什么都没有（当时处理器一行日志都不写）。这类错误语法检查抓不到（字符串里的名字合法），
    只有「名字能不能解析」这一条能抓住。

    做法：把主文件解析成 AST，找到所有 Add_MouseLeftButtonUp / Add_Click 这类事件挂接，
    逐个进它第二个参数（处理器脚本块）里，把里面的命令名掏出来挨个 Get-Command。
    #>
    [CmdletBinding()] param()
    $res = [pscustomobject]@{ Checked = 0; Missing = @() }
    try {
        $errs = $null
        $ast = [System.Management.Automation.Language.Parser]::ParseFile(
            (Join-Path $PSScriptRoot 'ClevoHelper.ps1'), [ref]$null, [ref]$errs)
        $calls = $ast.FindAll({
            param($a)
            $a -is [System.Management.Automation.Language.CommandAst] -and
            ([string]$a.GetCommandName()) -match '^Add_(MouseLeftButtonUp|MouseLeftButtonDown|Click|Checked|Unchecked|ValueChanged|SelectionChanged|MouseWheel|KeyDown|Loaded)$'
        }, $true)
        foreach ($c in $calls) {
            foreach ($el in $c.CommandElements) {
                $sbAst = $el -as [System.Management.Automation.Language.ScriptBlockExpressionAst]
                if (-not $sbAst) { continue }
                $inner = $sbAst.ScriptBlock.FindAll({
                    param($x) $x -is [System.Management.Automation.Language.CommandAst]
                }, $true)
                foreach ($cmd in $inner) {
                    $name = [string]$cmd.GetCommandName()
                    if (-not $name) { continue }
                    if ($name -match '^(if|elseif|foreach|foreach-object|while|for|return|try|catch|throw|switch|do|until)$') { continue }
                    $res.Checked++
                    if (-not (Get-Command -Name $name -ErrorAction SilentlyContinue)) {
                        $res.Missing += ('{0}（第 {1} 行）' -f $name, $cmd.Extent.StartLineNumber)
                    }
                }
            }
        }
    }
    catch { $res.Missing += ('检查器本身出错：' + $_.Exception.Message) }
    $res
}
'@
$t2 = $t2.TrimEnd() + "`n" + $func + "`n"
Save-Lf $ps1 $t2

# ---------- ③ ClevoHelper.ps1：自检里调用它 ----------
$ch = Join-Path $root 'ClevoHelper.ps1'
$t3 = [System.IO.File]::ReadAllText($ch).Replace("`r`n", "`n")
$anchor3 = "else { Write-Dbg 'SELFTEST wiring: PASS（每个该接的控件都接了事件）' }"
Must $t3 $anchor3 'selftest wiring PASS'
$add = $anchor3 + @'

# ---- 处理器里的命令名必须存在（真事故见 Test-HandlerCommands 的注释：Set-Status 不存在，
#      点一下就把面板送走）。放在接线自检后面：接线自检管「有没有接」，这条管「接了能不能跑」。----
$script:HandlerCmds = Test-HandlerCommands
Write-Dbg ('SELFTEST handler-cmds: 检查={0} 缺={1}' -f $script:HandlerCmds.Checked, $script:HandlerCmds.Missing.Count)
if ($script:HandlerCmds.Missing.Count) {
    Write-Dbg 'SELFTEST handler-cmds FAIL:'
    foreach ($m in $script:HandlerCmds.Missing) { Write-Dbg ('SELFTEST handler-cmds   - ' + $m) }
} else { Write-Dbg 'SELFTEST handler-cmds: PASS（处理器里的命令名全能解析）' }
'@
$t3 = $t3.Replace($anchor3, $add)
Save-Lf $ch $t3

# ---------- 语法检查 ----------
$bad = 0
foreach ($f in Get-ChildItem $root -Filter *.ps1 | Where-Object { $_.Name -notlike '*.bak-*' }) {
    $e = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile($f.FullName, [ref]$null, [ref]$e)
    if ($e -and $e.Count) { $bad++; "✘ $($f.Name): $($e[0].Message)" }
}
if ($bad -eq 0) { '✔ 全部 .ps1 语法通过' }

'--- 核对 ---'
'panel-core 里有 Set-Status: ' + [bool](Select-String -Path $pc -Pattern '^function Set-Status' -Quiet)
'panel-selftest 有 Test-HandlerCommands: ' + [bool](Select-String -Path $ps1 -Pattern '^function Test-HandlerCommands' -Quiet)
'ClevoHelper 调用了它: ' + [bool](Select-String -Path $ch -Pattern '\$script:HandlerCmds = Test-HandlerCommands' -Quiet)
'Set-Status 调用点（应仍为 7）: ' + (Select-String -Path $ch -Pattern 'Set-Status' | Measure-Object).Count

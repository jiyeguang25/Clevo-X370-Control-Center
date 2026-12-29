# r23b：修 Test-HandlerCommands 的假通过（自检报「检查=0 缺=0」= 探测器失效）
# 根因：$n.Btn.Add_MouseLeftButtonUp({...}) 是 **InvokeMemberExpressionAst**（方法调用），
# 不是 CommandAst。原来的查询按 CommandAst 找 Add_*，永远找不到 → 检查数为 0 → 假 PASS。
# 这正是这个项目自己总结过的坑：「缺 0 个不代表没问题，也可能探测器没工作」。
$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\panel-selftest.ps1'
Copy-Item $f ($f + '.bak-r23b') -Force
$t = [System.IO.File]::ReadAllText($f).Replace("`r`n", "`n")

$startMark = 'function Test-HandlerCommands {'
$i1 = $t.IndexOf($startMark)
if ($i1 -lt 0) { throw '找不到 Test-HandlerCommands' }

# 找到函数结尾：从函数体第一个 { 起做括号配平（跳过单引号/双引号字符串里的花括号）
$brace = $t.IndexOf('{', $i1)
$depth = 0; $i = $brace; $inStr = $null; $esc = $false
while ($i -lt $t.Length) {
    $ch = $t[$i]
    if ($inStr) {
        if ($esc) { $esc = $false }
        elseif ($ch -eq '\') { $esc = $true }
        elseif ($ch -eq $inStr) { $inStr = $null }
    } else {
        if ($ch -eq "'" -or $ch -eq '"') { $inStr = $ch }
        elseif ($ch -eq '{') { $depth++ }
        elseif ($ch -eq '}') { $depth--; if ($depth -eq 0) { break } }
    }
    $i++
}
$end = $i
if ($end -le $brace) { throw '括号配平失败' }
$old = $t.Substring($i1, $end - $i1 + 1)

$new = @'
function Test-HandlerCommands {
    <#
    事件处理器里出现的命令名，必须真的存在。
    起因（真事故）：电池页「生成 ↗」的处理器第一行写 Set-Status —— 这个函数从来没定义过。
    每次点击都在第一行抛 CommandNotFoundException，catch 里又调一次同一个名字，异常逃出
    处理器被 WPF 当未处理异常 → 面板进程消失。用户看到的是「点一下就关了」，日志却是空的
    （当时处理器一行日志都不写）。语法检查抓不到这种错：名字是合法字符串，能不能解析只有
    Get-Command 知道。

    做法：把主文件解析成 AST，找所有 Add_MouseLeftButtonUp / Add_Click 这类**方法调用**
    （注意：$n.X.Add_Click({...}) 是 InvokeMemberExpressionAst，不是 CommandAst ——
    第一版按 CommandAst 找，结果永远 0 个，报了个假 PASS），再进它们的脚本块里把命令名
    全部掏出来挨个 Get-Command。

    检查数为 0 一律算失败：那说明探测器没工作，不是"没有问题"。
    #>
    [CmdletBinding()] param()
    $res = [pscustomobject]@{ Checked = 0; Handlers = 0; Missing = @() }
    try {
        $target = Join-Path $PSScriptRoot 'ClevoHelper.ps1'
        $errs = $null
        $ast = [System.Management.Automation.Language.Parser]::ParseFile($target, [ref]$null, [ref]$errs)

        $invokes = $ast.FindAll({
            param($a)
            $a -is [System.Management.Automation.Language.InvokeMemberExpressionAst] -and
            ([string]$a.Member.Value) -match '^Add_(MouseLeftButtonUp|MouseLeftButtonDown|Click|Checked|Unchecked|ValueChanged|SelectionChanged|MouseWheel|KeyDown|Loaded)$'
        }, $true)

        foreach ($inv in $invokes) {
            $res.Handlers++
            # 参数里有脚本块（{...} 或 {...}.GetNewClosure() 都算），把里面的命令名掏出来
            $blocks = $inv.FindAll({
                param($x) $x -is [System.Management.Automation.Language.ScriptBlockExpressionAst]
            }, $true)
            foreach ($sb in $blocks) {
                $cmds = $sb.ScriptBlock.FindAll({
                    param($c) $c -is [System.Management.Automation.Language.CommandAst]
                }, $true)
                foreach ($cmd in $cmds) {
                    $name = [string]$cmd.GetCommandName()
                    if (-not $name) { continue }
                    # 关键字虽然解析成 CommandAst，但不是命令
                    if ($name -match '^(if|elseif|else|foreach|foreach-object|while|for|return|try|catch|throw|switch|do|until|break|continue)$') { continue }
                    $res.Checked++
                    if (-not (Get-Command -Name $name -ErrorAction SilentlyContinue)) {
                        $res.Missing += ('{0}（第 {1} 行）' -f $name, $cmd.Extent.StartLineNumber)
                    }
                }
            }
        }
        if ($res.Handlers -eq 0) { $res.Missing += '探测器失效：一个事件挂接都没找到，结论不可信' }
        elseif ($res.Checked -eq 0) { $res.Missing += '探测器失效：找到了挂接但没掏出任何命令名' }
    }
    catch { $res.Missing += ('检查器本身出错：' + $_.Exception.Message) }
    $res
}
'@
$t = $t.Substring(0, $i1) + $new + $t.Substring($end + 1)

# 日志行也把 Handlers 带上，方便判断探测器有没有工作
$t = $t.Replace(
    "Write-Dbg ('SELFTEST handler-cmds: 检查={0} 缺={1}' -f `$script:HandlerCmds.Checked, `$script:HandlerCmds.Missing.Count)",
    "Write-Dbg ('SELFTEST handler-cmds: 挂接={0} 检查={1} 缺={2}' -f `$script:HandlerCmds.Handlers, `$script:HandlerCmds.Checked, `$script:HandlerCmds.Missing.Count)")

[System.IO.File]::WriteAllText($f, $t.Replace("`n", "`r`n"), (New-Object System.Text.UTF8Encoding($true)))

# 同步改主文件里那行日志（在 ClevoHelper.ps1）
$mf = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
Copy-Item $mf ($mf + '.bak-r23b') -Force
$m = [System.IO.File]::ReadAllText($mf)
$m = $m.Replace(
    "Write-Dbg ('SELFTEST handler-cmds: 检查={0} 缺={1}' -f `$script:HandlerCmds.Checked, `$script:HandlerCmds.Missing.Count)",
    "Write-Dbg ('SELFTEST handler-cmds: 挂接={0} 检查={1} 缺={2}' -f `$script:HandlerCmds.Handlers, `$script:HandlerCmds.Checked, `$script:HandlerCmds.Missing.Count)")
[System.IO.File]::WriteAllText($mf, $m, (New-Object System.Text.UTF8Encoding($true)))

# 语法检查
foreach ($p in $f, $mf) {
    $e = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile($p, [ref]$null, [ref]$e)
    if ($e -and $e.Count) { "✘ $p : $($e[0].Message)" } else { "✔ 语法通过 $([System.IO.Path]::GetFileName($p))" }
}

# 负向对照：拿一份把 Set-Status 改成 Set-StatusBogus 的副本，确认检查器真能抓到
$tmpDir = Join-Path $env:TEMP 'handlchk'
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null
$copy = Join-Path $tmpDir 'ClevoHelper.ps1'
(Get-Content $mf -Raw).Replace('Set-Status ', 'Set-StatusBogus ') | Set-Content $copy -Encoding UTF8
Copy-Item $f (Join-Path $tmpDir 'panel-selftest.ps1') -Force
$probe = @'
$ErrorActionPreference = 'Stop'
. "$env:TEMP\handlchk\panel-selftest.ps1"
$r = Test-HandlerCommands
"挂接=$($r.Handlers) 命令=$($r.Checked) 缺=$($r.Missing.Count)"
$r.Missing | Select-Object -First 5 | ForEach-Object { '  - ' + $_ }
'@
$probe | Set-Content (Join-Path $tmpDir 'run.ps1') -Encoding UTF8
'--- 负向对照（应该报出 Set-StatusBogus）---'
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $tmpDir 'run.ps1') 2>&1
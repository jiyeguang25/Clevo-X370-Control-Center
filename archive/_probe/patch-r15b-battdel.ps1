# patch-r15b-battdel.ps1 — 电池报告「删除」入口（省得自己去目录里找文件）
$ErrorActionPreference = 'Stop'
$src = 'C:\Users\yeguang\DSH\ClevoHelper\src'
$ui = Join-Path $src 'ClevoHelper.ps1'

function Get-Text([string]$p) { [System.IO.File]::ReadAllText($p).Replace("`r`n", "`n") }
function Set-Text([string]$p, [string]$t) { [System.IO.File]::WriteAllText($p, $t, (New-Object System.Text.UTF8Encoding($true))) }
if (-not (Test-Path ($ui + '.bak-r15b'))) { Copy-Item $ui ($ui + '.bak-r15b') -Force }

$t = Get-Text $ui

# 1) XAML：生成报告 后面加「删除」
$anchor = '<TextBlock x:Name="BhReport" Text="生成报告 ↗"'
$i = $t.IndexOf($anchor)
if ($i -lt 0) { throw '没找到 BhReport 行' }
$iEnd = $t.IndexOf('/>' + "`n", $i)
if ($iEnd -lt 0) { throw '没找到 BhReport 行尾' }
$del = @'
                  <TextBlock x:Name="BhDel" Text="删除" Foreground="#FFE38A6F" FontSize="11" Margin="10,0,0,0" VerticalAlignment="Center" Cursor="Hand"/>
'@ -replace "`r`n", "`n"
$t = $t.Insert($iEnd + 3, $del)

# 2) $names 补 BhDel
$anchorNames = '$names += @(''BhTrend'', ''BhTrendTxt'', ''BhReport'')'
$i = $t.IndexOf($anchorNames)
if ($i -lt 0) { throw '没找到 $names 追加行' }
$t = $t.Insert($i, '$names += @(''BhDel'')' + "`n")

# 3) 点击删除：删报告文件，缓存不动（火花线还要用）
$anchorBtn = '# ---- 「生成报告」：只在用户点了才跑 powercfg（约 1 秒），跑完由系统默认程序打开 ----'
$i = $t.IndexOf($anchorBtn)
if ($i -lt 0) { throw '没找到生成报告处理块' }
$iBlockEnd = $t.IndexOf('})' + "`n", $i)
if ($iBlockEnd -lt 0) { throw '没找到生成报告处理块结尾' }
$handler = @'
# ---- 「删除」：删掉生成出来的报告文件；容量历史走 7 天缓存，删报告不影响折线 ----
$n.BhDel.Add_MouseLeftButtonUp({
    try {
        $rp = Get-BatteryReportPath
        if (-not (Test-Path $rp)) { Set-Status '还没有生成过电池报告'; return }
        Remove-Item $rp -Force -ErrorAction Stop
        Set-Status ('已删除电池报告：' + $rp)
    } catch { Set-Status ('删除失败（可能还开在浏览器里）：' + $_.Exception.Message) }
})
'@ -replace "`r`n", "`n"
$t = $t.Insert($iBlockEnd + 3, $handler + "`n")

Set-Text $ui $t
Write-Host '[1/1] ClevoHelper.ps1  电池信息卡：生成报告 ↗ / 删除'

Write-Host '--- 语法检查 ---'
$errs = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($ui, [ref]$null, [ref]$errs)
'ClevoHelper.ps1 错误 ' + ($errs | Measure-Object).Count
if ($errs) { $errs | Select-Object -First 3 | ForEach-Object { '   ' + $_.Message } }
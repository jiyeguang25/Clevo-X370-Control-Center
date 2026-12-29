# patch-r15-batttrend.ps1 — 电池容量历史（周粒度折线）+ 「生成报告」入口
# 数据源：powercfg /batteryreport → "Battery capacity history" 表（7 天一段）
# 位置：电池页「电池信息」卡的第三行（跨两列），不新开卡片，避免超页高
$ErrorActionPreference = 'Stop'
$src = 'C:\Users\yeguang\DSH\ClevoHelper\src'
$misc = Join-Path $src 'misc.ps1'
$ui = Join-Path $src 'ClevoHelper.ps1'
$paint = Join-Path $src 'panel-paint.ps1'

function Get-Text([string]$p) { [System.IO.File]::ReadAllText($p).Replace("`r`n", "`n") }
function Set-Text([string]$p, [string]$t) { [System.IO.File]::WriteAllText($p, $t, (New-Object System.Text.UTF8Encoding($true))) }
foreach ($f in @($misc, $ui, $paint)) { if (-not (Test-Path ($f + '.bak-r15'))) { Copy-Item $f ($f + '.bak-r15') -Force } }

# ---------------- 1) misc.ps1：报告生成 + 历史解析 + 火花线 ----------------
$t = Get-Text $misc
if ($t -match 'function Get-BatteryHistory') { throw 'misc.ps1 已经有 Get-BatteryHistory 了，别重复加' }
$add = @'

# ---------------- 电池报告 / 容量历史 -----------------------------------------
# Windows 自己每周记一次"满充容量"，这份数据只有 powercfg /batteryreport 的 HTML 里有。
# 循环次数这块电池不提供（报告里 CYCLE COUNT 是空的），但容量历史是实的，衰减看得见。
function Get-BatteryReportPath {
    <# 报告落在 artifacts 目录，和日志放一起。 #>
    [CmdletBinding()] param()
    $dir = Join-Path $env:LOCALAPPDATA 'ClevoHelper\artifacts'
    if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    Join-Path $dir 'battery-report.html'
}

function Update-BatteryReport {
    <# 生成 Windows 电池报告。约 1 秒。返回 @{ Ok; Path; Error }。 #>
    [CmdletBinding()] param()
    $p = Get-BatteryReportPath
    try {
        if (Test-Path $p) { Remove-Item $p -Force -ErrorAction SilentlyContinue }
        $exe = Join-Path $env:WINDIR 'System32\powercfg.exe'
        $out = & $exe /batteryreport /output $p 2>&1
        if (-not (Test-Path $p)) { return [pscustomobject]@{ Ok = $false; Path = $p; Error = ([string]$out) } }
        [pscustomobject]@{ Ok = $true; Path = $p; Error = '' }
    }
    catch { [pscustomobject]@{ Ok = $false; Path = $p; Error = $_.Exception.Message } }
}

function Get-BatteryHistory {
    <# 满充容量历史（7 天一段）。7 天内复用缓存，避免每次启动都跑 powercfg。 #>
    [CmdletBinding()]
    param([switch]$Refresh)
    $cache = Join-Path (Split-Path -Parent (Get-BatteryReportPath)) 'battery-history.json'
    if (-not $Refresh -and (Test-Path $cache)) {
        try {
            $c = Get-Content $cache -Raw -Encoding UTF8 | ConvertFrom-Json
            if ($c.At -and ((Get-Date) - [datetime]$c.At).TotalDays -lt 7 -and $c.Points) {
                return [pscustomobject]@{ Source = 'cache'; At = [datetime]$c.At; Points = @($c.Points); Error = '' }
            }
        }
        catch { }
    }
    $r = Update-BatteryReport
    if (-not $r.Ok) { return [pscustomobject]@{ Source = 'none'; At = $null; Points = @(); Error = $r.Error } }
    $pts = @()
    try {
        $h = [System.IO.File]::ReadAllText($r.Path)
        $flat = ($h -replace '(?s)<style.*?</style>', '' -replace '(?s)<script.*?</script>', '' -replace '<[^>]+>', ' ' -replace '&nbsp;', '') -replace '\s+', ' '
        foreach ($m in [regex]::Matches($flat, '(\d{4}-\d{2}-\d{2})\s*-\s*(\d{4}-\d{2}-\d{2})\s*([\d,]+)\s*mWh\s*([\d,]+)\s*mWh')) {
            $full = [int]($m.Groups[3].Value -replace ',', '')
            $des = [int]($m.Groups[4].Value -replace ',', '')
            if ($des -gt 0 -and $full -gt 0) {
                $pts += [pscustomobject]@{
                    Start  = $m.Groups[1].Value
                    End    = $m.Groups[2].Value
                    Full   = $full
                    Design = $des
                    Health = [Math]::Round(100.0 * $full / $des, 1)
                }
            }
        }
    }
    catch { }
    try { [pscustomobject]@{ At = (Get-Date); Points = $pts } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $cache -Encoding UTF8 } catch { }
    [pscustomobject]@{ Source = 'report'; At = (Get-Date); Points = $pts; Error = '' }
}

function Format-Sparkline {
    <# 把一串数值画成 ▁▂▃▄▅▆▇█ 的火花线。少于两点返回「—」。 #>
    [CmdletBinding()]
    param([double[]]$Values)
    if (-not $Values -or $Values.Count -lt 2) { return '—' }
    $blocks = @([char]0x2581, [char]0x2582, [char]0x2583, [char]0x2584, [char]0x2585, [char]0x2586, [char]0x2587, [char]0x2588)
    $min = ($Values | Measure-Object -Minimum).Minimum
    $max = ($Values | Measure-Object -Maximum).Maximum
    if ($max -eq $min) { return (-join ($blocks[4] * $Values.Count)) }
    -join ($Values | ForEach-Object { $blocks[[int][Math]::Round(($_-$min)/($max-$min)*7)] })
}
'@ -replace "`r`n", "`n"
Set-Text $misc ($t.TrimEnd() + "`n" + $add)
Write-Host '[1/3] misc.ps1  新增 Get-BatteryReportPath / Update-BatteryReport / Get-BatteryHistory / Format-Sparkline'

# ---------------- 2) ClevoHelper.ps1：卡片第三行 + $names + 启动读取 + 点击 ----------------
$t = Get-Text $ui

$iInfo = $t.IndexOf('Text="电池信息"')
if ($iInfo -lt 0) { throw 'ui: 没找到 电池信息 卡' }
$iLeft = $t.IndexOf('x:Name="BhLeft"', $iInfo)
if ($iLeft -lt 0) { throw 'ui: 没找到 BhLeft' }
$iEnd = $t.IndexOf('</Grid>', $iLeft)
if ($iEnd -lt 0) { throw 'ui: 没找到 电池信息 卡的 </Grid>' }

# 2a) 行定义 2 → 3
$rowOld = '<RowDefinition Height="Auto"/><RowDefinition Height="Auto"/>'
$iRow = $t.IndexOf($rowOld, $iInfo)
if ($iRow -lt 0 -or $iRow -gt $iLeft) { throw 'ui: 电池信息 卡的 RowDefinitions 定位失败' }
$t = $t.Remove($iRow, $rowOld.Length).Insert($iRow, '<RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/>')

# 2b) 第三行：容量历史 + 火花线 + 生成报告
$iEnd = $t.IndexOf('</Grid>', $t.IndexOf('x:Name="BhLeft"', $iInfo))
$row3 = @'
                  <!-- 容量历史：Windows 每周记一次满充容量，衰减看得见（循环次数这块电池不报）。
                       点「生成报告」会现跑 powercfg，然后由系统默认程序打开完整报告。 -->
                  <StackPanel Grid.Row="2" Grid.ColumnSpan="2" Orientation="Horizontal" Margin="0,6,0,0">
                    <TextBlock Text="容量历史 " Foreground="#FF8A93A6" FontSize="11" VerticalAlignment="Center"/>
                    <TextBlock x:Name="BhTrend" Text="--" Foreground="#FFB98BFF" FontSize="11.5" FontFamily="Consolas" VerticalAlignment="Center"/>
                    <TextBlock x:Name="BhTrendTxt" Text="" Foreground="#FF98A1B3" FontSize="11" Margin="8,0,0,0" VerticalAlignment="Center"/>
                    <TextBlock x:Name="BhReport" Text="生成报告 ↗" Foreground="#FF57B0FF" FontSize="11" Margin="10,0,0,0" VerticalAlignment="Center" Cursor="Hand"/>
                  </StackPanel>
'@ -replace "`r`n", "`n"
$t = $t.Insert($iEnd, $row3)

# 2c) $names 里补三个名字（要在 FindName 建表之前）
$anchorNames = 'foreach ($k in $names) { $n[$k] = $script:Win.FindName($k) }'
$iNames = $t.IndexOf($anchorNames)
if ($iNames -lt 0) { throw 'ui: 没找到 FindName 建表行' }
$t = $t.Insert($iNames, '$names += @(''BhTrend'', ''BhTrendTxt'', ''BhReport'')' + "`n")

# 2d) 启动时读容量历史（有 7 天缓存，通常 0ms）
$anchorBh = '$script:BattHealth = Get-BatteryHealth'
$iBh = $t.IndexOf($anchorBh)
if ($iBh -lt 0) { throw 'ui: 没找到 $script:BattHealth = Get-BatteryHealth' }
$iLineEnd = $t.IndexOf("`n", $iBh)
$t = $t.Insert($iLineEnd + 1, '$script:BattHistory = Get-BatteryHistory   # 满充容量历史（7 天缓存，来自 powercfg 报告）' + "`n")

# 2e) 点击「生成报告」：现跑 powercfg → 刷新折线 → 交给系统默认程序打开
$anchorBtn = '$n.TabBtnSys.Add_MouseLeftButtonUp({ $script:LedSel.Tab = ''sys'' })'
$iBtn = $t.IndexOf($anchorBtn)
if ($iBtn -lt 0) { throw 'ui: 没找到 TabBtnSys 的事件行' }
$iBtnEnd = $t.IndexOf("`n", $iBtn)
$handler = @'
# ---- 「生成报告」：只在用户点了才跑 powercfg（约 1 秒），跑完由系统默认程序打开 ----
$n.BhReport.Add_MouseLeftButtonUp({
    try {
        Set-Status '正在生成电池报告…'
        $r = Update-BatteryReport
        if (-not $r.Ok) { Set-Status ('生成失败：' + $r.Error); return }
        $script:BattHistory = Get-BatteryHistory -Refresh
        Set-Status ('已生成电池报告：' + $r.Path)
        Start-Process -FilePath $r.Path
    } catch { Set-Status ('生成报告出错：' + $_.Exception.Message) }
})
'@ -replace "`r`n", "`n"
$t = $t.Insert($iBtnEnd + 1, $handler + "`n")

Set-Text $ui $t
Write-Host '[2/3] ClevoHelper.ps1  电池信息卡第三行 + $names + 启动读取 + 点击处理'

# ---------------- 3) panel-paint.ps1：回填火花线与首尾健康度 ----------------
$t = Get-Text $paint
$anchor = '$n.BhTemp.Text = '
$iT = $t.IndexOf($anchor)
if ($iT -lt 0) { throw 'paint: 没找到 BhTemp 赋值' }
$iLineEnd = $t.IndexOf("`n", $iT)
$paintAdd = @'
            # ---- 容量历史：每条 7 天一段，画成火花线；首尾各标一个健康度 ----
            $hh = $script:BattHistory
            if ($hh -and $hh.Points -and $hh.Points.Count -ge 2) {
                $vals = [double[]]@($hh.Points | ForEach-Object { [double]$_.Health })
                $n.BhTrend.Text = Format-Sparkline $vals
                $n.BhTrendTxt.Text = ('{0:N1}% → {1:N1}%（{2} 段）' -f $vals[0], $vals[$vals.Count - 1], $vals.Count)
            }
            else {
                $n.BhTrend.Text = '—'
                $n.BhTrendTxt.Text = '（点右侧生成报告）'
            }
'@ -replace "`r`n", "`n"
$t = $t.Insert($iLineEnd + 1, $paintAdd)
Set-Text $paint $t
Write-Host '[3/3] panel-paint.ps1  回填 BhTrend / BhTrendTxt'

Write-Host ''
Write-Host '--- 语法检查 ---'
foreach ($f in @('ClevoHelper.ps1', 'panel-paint.ps1', 'misc.ps1', 'panel-core.ps1')) {
    $p = Join-Path $src $f
    $errs = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile($p, [ref]$null, [ref]$errs)
    '{0,-20} 错误 {1}' -f $f, ($errs | Measure-Object).Count
    if ($errs) { $errs | Select-Object -First 3 | ForEach-Object { '   ' + $_.Message } }
}

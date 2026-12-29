# measure-ux.ps1 — 只读测量：解析 XAML（不 Show、不碰鼠标、不写 EC），
# 逐页量出每个信息块的 ActualHeight / Margin / 行内控件宽度，供信息层级与密度决策取证。
# 用法：powershell.exe -NoProfile -STA -File .\_probe\ux\measure-ux.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase | Out-Null

$srcDir = 'C:\Users\yeguang\DSH\ClevoHelper\src'
$srcTxt = Join-Path $srcDir 'ClevoHelper.ps1'
$text = Get-Content -LiteralPath $srcTxt -Raw -Encoding UTF8

$hdr = '$xaml = @"'
$i0 = $text.IndexOf($hdr)
$i1 = $text.IndexOf("`r`n`"@", $i0)
if ($i1 -lt 0) { $i1 = $text.IndexOf("`n`"@", $i0) }
$head = $text.Substring(0, $i1 + 4)
$lit = "'" + ($srcDir -replace "'", "''") + "'"
$head = $head.Replace('$PSScriptRoot', $lit)
$head = [regex]::Replace($head, '(?m)^\s*exit 0\s*$', '# [measure] 抑制单实例 exit 0')
. ([scriptblock]::Create($head))

$win = [Windows.Markup.XamlReader]::Parse($xaml)

# 真实长度的示例文字（与 _xaml-probe.ps1 的 $sample 同源，保证与 r12 渲染图可比）
$sample = @{
    'BhHealth' = '88.6 %'; 'BhCycles' = '11.4 %'; 'BhDesign' = '103,056 mWh'; 'BhFull' = '91,352 mWh'
    'BhNow' = '72,671 mWh'; 'BhVolt' = '16.31 V'; 'BhRate' = '放电 12.4 W'; 'BhTemp' = '28.6 ℃'
    'BhMfr' = 'SMP'; 'BhDev' = 'DELL 4K1VY42'; 'BhChem' = 'LiP'; 'BhLeft' = '接电源'
    'BhTrend' = '█▇▃▃▃▂▁'; 'BhTrendTxt' = '91.8% → 88.6%'
    'BattText' = '72% · 放电中'
    'BattAdvice' = '建议：电量低于 20% 时接上电源，长期插电建议把充电上限设到 80%。'
    'ChargerHint' = '当前 70%–80%：插着也只在低于 70% 时充，到 80% 停。   ·   点「自定义」可改阈值'
    'CurveHealth' = '曲线 60℃→45% / 85℃→65%，两段都在安全区内。'
    'ModeText' = '风扇 自定义'; 'CurveText' = '60℃ 45% · 85℃ 65%'
    'GpuNow' = '当前启动模式：dGPU 独显'
    'DevKb' = 'VID_048D / PID_8910 · ITE 829x'; 'DevTp' = 'HID-compliant mouse · HID'
    'Dev_Model' = 'X17 Pro Max'; 'Dev_Serial' = 'NKX370SNVG0000003C00530'; 'Dev_Bios' = '1.07.10TCOLO'
    'Dev_Windows' = 'Microsoft Windows 11 家庭中文版 10.0.26100'
    'Dev_Cpu' = '13th Gen Intel(R) Core(TM) i9-13900HX'; 'Dev_Ram' = '31.7 GB'
    'CpuTemp' = '72'; 'CpuFreq' = '4.21'; 'CpuPower' = '38'; 'CpuUtil' = '18'; 'CpuRpm' = '2450'; 'CpuDutyText' = '42%'
    'GpuTemp' = '37'; 'GpuFreq' = '1.35'; 'GpuPower' = '22'; 'GpuUtil' = '7'; 'GpuRpm' = '0'; 'GpuDutyText' = '0% 停转'
    'MemText' = '16 GB / 32 GB · 4800 MHz'; 'MemPct' = '50%'
    'PhysDiskText' = 'C: 953 GB · D: 953 GB'
    'Vol0Name' = 'C:'; 'Vol0Size' = '412 GB 可用 / 953 GB'; 'Vol0Type' = 'NVMe'
    'Vol1Name' = 'D:'; 'Vol1Size' = '806 GB 可用 / 953 GB'; 'Vol1Type' = 'NVMe'
    'RunUp' = '2 小时 14 分'; 'RunFreq' = '1000 ms'; 'RunLogSize' = '412 KB'
    'RunLogPath' = '%LOCALAPPDATA%\ClevoHelper\artifacts\monitor-debug.log'
    'About_Version' = 'v1.3'; 'About_Built' = '2026-10-28 23:58'; 'About_Mode' = '单文件 exe（已部署）'
    'About_ExePath' = 'C:\Users\yeguang\AppData\Local\ClevoHelper\ClevoHelper.exe'
    'About_DataDir' = 'C:\Users\yeguang\AppData\Local\ClevoHelper'
    'AboutName' = '极夜光'; 'AboutTitle' = 'ClevoHelper v1.5'; 'AboutMail' = 'yeguang225@outlook.com'
    'AboutTagline' = '蓝天 Clevo X370SN · G-Helper 风格控制中心（自包含单文件）'
    'TitleTemps' = 'CPU 72° · GPU 37°'; 'SceneHint' = '点一下同时改电源、风扇、键盘灯、亮度（自定义曲线不受影响）'
    'StatusText' = '已同步 · 性能 / 自定义 / 独显 / 静态红'
}
foreach ($k in $sample.Keys) {
    $c = $win.FindName($k); if ($null -ne $c -and ($c -is [System.Windows.Controls.TextBlock])) { $c.Text = $sample[$k] }
}
foreach ($k in 'NowPower', 'NowFan', 'NowGpu', 'NowKb') { $c = $win.FindName($k); if ($c) { $c.Text = '性能' } }

function Measure-Panel($panel, [double]$w) {
    $panel.Measure((New-Object System.Windows.Size($w, [double]::PositiveInfinity)))
    $panel.Arrange((New-Object System.Windows.Rect(0, 0, $w, $panel.DesiredSize.Height)))
    $panel.UpdateLayout()
}

function Short([string]$s) {
    if (-not $s) { return '' }
    $s = $s -replace '\s+', ' '
    if ($s.Length -gt 26) { $s = $s.Substring(0, 26) + '…' }
    return $s
}

function Get-Snip($el) {
    $tb = $null
    if ($el -is [System.Windows.Controls.TextBlock]) { $tb = $el }
    elseif ($el -is [System.Windows.Controls.ContentControl] -and $el.Content -is [System.Windows.Controls.TextBlock]) { $tb = $el.Content }
    if ($null -ne $tb -and $tb.Text) { return (Short $tb.Text) }
    # 子层再找一个 TextBlock 当标签
    if ($el -is [System.Windows.DependencyObject]) {
        $n = [System.Windows.Media.VisualTreeHelper]::GetChildrenCount($el)
        for ($i = 0; $i -lt [Math]::Min($n, 6); $i++) {
            $ch = [System.Windows.Media.VisualTreeHelper]::GetChild($el, $i)
            if ($ch -is [System.Windows.Controls.TextBlock] -and $ch.Text) { return (Short $ch.Text) }
        }
    }
    return ''
}

$pageW = 392.0
Write-Output ('=== 页内容宽 {0} / 页框可用高 454（480-14-12）===' -f $pageW)

foreach ($t in 'State', 'Perf', 'Kb', 'Batt', 'Misc', 'Sys', 'About') {
    $sv = $win.FindName("Tab$t")
    $panel = $sv.Content
    Measure-Panel $panel $pageW
    $h = [Math]::Round($panel.ActualHeight, 1)
    Write-Output ''
    Write-Output ('---- Tab{0}  内容总高 {1} px / 454  （余 {2} px） ----' -f $t, $h, [Math]::Round(454 - $h, 1))
    $i = 0
    foreach ($ch in $panel.Children) {
        $i++
        $nm = ''
        try { $nm = [string]$ch.GetValue([System.Windows.FrameworkElement]::NameProperty) } catch { }
        $vis = 'V'
        try { if ($ch.Visibility -ne 'Visible') { $vis = 'H' } } catch { }
        $m = ''
        try { $m = ('{0},{1},{2},{3}' -f [int]$ch.Margin.Left, [int]$ch.Margin.Top, [int]$ch.Margin.Right, [int]$ch.Margin.Bottom) } catch { }
        Write-Output ('  {0,2}. {1} {2,-16} h={3,6}  m={4,-12} {5}' -f $i, $vis, ($(if ($nm) { $nm } else { $ch.GetType().Name })), [Math]::Round($ch.ActualHeight, 1), $m, (Get-Snip $ch))
    }
}

# ---- 关键行内控件宽度（横向是否够用） ----
Write-Output ''
Write-Output '=== 行内控件宽度（内容列宽 = 392 - 66 = 326）==='
foreach ($rn in 'ChgStartRow', 'ChgStopRow', 'ChargerRow', 'ScenePillRow', 'PowerPillRow', 'GpuPillRow', 'FanPillRow', 'LedModeRow', 'LedDirPillRow', 'RgbBrightRow', 'LedSpeedRow') {
    $row = $win.FindName($rn)
    if ($null -eq $row) { Write-Output ("  {0}: 不存在" -f $rn); continue }
    $ws = @()
    foreach ($c in $row.Children) { $ws += ('{0}={1}' -f '', [Math]::Round($c.ActualWidth, 1)) }
    $tot = 0.0; foreach ($c in $row.Children) { $tot += $c.ActualWidth + $c.Margin.Right }
    Write-Output ('  {0,-14} 子项 {1,2} 个  行宽 {2,6} px  （超 326 的溢出 {3} px）' -f $rn, $row.Children.Count, [Math]::Round($tot, 1), [Math]::Round($tot - 326, 1))
    $d = @(); foreach ($c in $row.Children) { $d += [Math]::Round($c.ActualWidth, 1) }
    if ($d.Count -le 12) { Write-Output ('      每颗宽: ' + ($d -join ' / ')) }
}

# ---- 竖排开关行（Device 页）实测行高 ----
Write-Output ''
Write-Output '=== 开关行（设备页）逐行高 ==='
foreach ($rn in 'TpRow', 'WkRow', 'FlRow', 'WsRow', 'NlRow', 'ScnARow', 'AutoRow', 'TrayRow') {
    $r = $win.FindName($rn)
    if ($null -eq $r) { continue }
    Write-Output ('  {0,-10} h={1,6} px' -f $rn, [Math]::Round($r.ActualHeight, 1))
}
Write-Output 'MEASURE-UX DONE'

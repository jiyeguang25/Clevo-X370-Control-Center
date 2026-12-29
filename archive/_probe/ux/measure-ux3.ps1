# measure-ux3.ps1 — 只读：按页统计信息项密度（只读文本 / 可点控件 / 超长截断覆盖 / 提示行）
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase | Out-Null
$srcDir = 'C:\Users\yeguang\DSH\ClevoHelper\src'
$text = Get-Content -LiteralPath (Join-Path $srcDir 'ClevoHelper.ps1') -Raw -Encoding UTF8
$i0 = $text.IndexOf('$xaml = @"')
$i1 = $text.IndexOf("`r`n`"@", $i0); if ($i1 -lt 0) { $i1 = $text.IndexOf("`n`"@", $i0) }
$head = $text.Substring(0, $i1 + 4)
$lit = "'" + ($srcDir -replace "'", "''") + "'"
$head = $head.Replace('$PSScriptRoot', $lit)
$head = [regex]::Replace($head, '(?m)^\s*exit 0\s*$', '# [measure] 抑制单实例 exit 0')
. ([scriptblock]::Create($head))
$win = [Windows.Markup.XamlReader]::Parse($xaml)

function Measure-Panel($panel, [double]$w) {
    $panel.Measure((New-Object System.Windows.Size($w, [double]::PositiveInfinity)))
    $panel.Arrange((New-Object System.Windows.Rect(0, 0, $w, $panel.DesiredSize.Height)))
    $panel.UpdateLayout()
}
function Walk($el, [ref]$acc) {
    $acc.Value += , $el
    if (-not ($el -is [System.Windows.DependencyObject])) { return }
    $n = 0; try { $n = [System.Windows.Media.VisualTreeHelper]::GetChildrenCount($el) } catch { return }
    for ($i = 0; $i -lt $n; $i++) { Walk ([System.Windows.Media.VisualTreeHelper]::GetChild($el, $i)) $acc }
}

foreach ($t in 'State', 'Perf', 'Kb', 'Batt', 'Misc', 'Sys', 'About') {
    $panel = $win.FindName("Tab$t").Content
    Measure-Panel $panel 392.0
    $all = @(); Walk $panel ([ref]$all)
    $vis = @($all | Where-Object { $_.Visibility -eq 'Visible' })
    $txt = @($vis | Where-Object { $_ -is [System.Windows.Controls.TextBlock] -and $_.Text -and $_.Text -ne '--' })
    $hand = @($vis | Where-Object { $_.Cursor -and "$($_.Cursor)" -ne 'Arrow' })
    $trim = @($vis | Where-Object { $_ -is [System.Windows.Controls.TextBlock] -and $_.TextTrimming -ne 'None' })
    $wrap = @($vis | Where-Object { $_ -is [System.Windows.Controls.TextBlock] -and $_.TextWrapping -eq 'Wrap' })
    Write-Output ('---- Tab{0}: 可见 TextBlock {1} / 带字 {2} / 可点 {3} / 截断 {4} / 换行 {5}' -f $t, @($vis | Where-Object { $_ -is [System.Windows.Controls.TextBlock] }).Count, $txt.Count, $hand.Count, $trim.Count, $wrap.Count)
    $byfs = @{}
    foreach ($x in $txt) { $k = [string]$x.FontSize; if (-not $byfs.ContainsKey($k)) { $byfs[$k] = 0 }; $byfs[$k]++ }
    Write-Output ('      字号分布: ' + (($byfs.GetEnumerator() | Sort-Object { [double]$_.Key }) | ForEach-Object { "{0}px×{1}" -f $_.Key, $_.Value }) -join '  ')
    $notrim = @($txt | Where-Object { $_.TextTrimming -eq 'None' -and $_.TextWrapping -ne 'Wrap' -and $_.ActualWidth -gt 60 })
    Write-Output ('      不截断也不换行的长文本 {0} 处: {1}' -f $notrim.Count, (($notrim | ForEach-Object { $nm = [string]$_.GetValue([System.Windows.FrameworkElement]::NameProperty); if (-not $nm) { $nm = '无名' }; "$nm(" + [Math]::Round($_.ActualWidth) + "px)" }) -join ', '))
}
Write-Output 'MEASURE-UX3 DONE'

# measure-ux4.ps1 — 只读：按真实窗口宽 468 布局，量出每页 ScrollViewer 实际内容宽（判定"内容列宽"到底是多少）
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
$root = $win.Content
$root.Measure((New-Object System.Windows.Size(468, [double]::PositiveInfinity)))
$root.Arrange((New-Object System.Windows.Rect(0, 0, 468, 700)))
$root.UpdateLayout()
foreach ($t in 'State', 'Perf', 'Kb', 'Batt', 'Misc', 'Sys', 'About') {
    $sv = $win.FindName("Tab$t")
    Write-Output ('  Tab{0,-6} ScrollViewer 宽 {1} 高 {2}  内容 Desired.W {3}' -f $t, [Math]::Round($sv.ActualWidth, 1), [Math]::Round($sv.ActualHeight, 1), [Math]::Round($sv.Content.DesiredSize.Width, 1))
}
$sp = $win.FindName('StatePanel')
Write-Output ('  StatePanel  W={0} H={1}  Padding={2}' -f [Math]::Round($sp.ActualWidth, 1), [Math]::Round($sp.ActualHeight, 1), $sp.Padding)
Write-Output ('  TabBtnState W={0} H={1}  （7 个页签等分）' -f [Math]::Round($win.FindName('TabBtnState').ActualWidth, 1), [Math]::Round($win.FindName('TabBtnState').ActualHeight, 1))
Write-Output 'MEASURE-UX4 DONE'

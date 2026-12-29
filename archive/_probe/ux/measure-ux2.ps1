# measure-ux2.ps1 — 只读：按页统计「说明性长文本」条目、字数与所占高度（判断无用信息 / 文字占屏比）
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
    if ($el -is [System.Windows.Controls.TextBlock]) { $acc.Value += , $el; return }
    if (-not ($el -is [System.Windows.DependencyObject])) { return }
    $n = 0
    try { $n = [System.Windows.Media.VisualTreeHelper]::GetChildrenCount($el) } catch { return }
    for ($i = 0; $i -lt $n; $i++) { Walk ([System.Windows.Media.VisualTreeHelper]::GetChild($el, $i)) $acc }
}

foreach ($t in 'State', 'Perf', 'Kb', 'Batt', 'Misc', 'Sys', 'About') {
    $panel = $win.FindName("Tab$t").Content
    Measure-Panel $panel 392.0
    $all = @(); Walk $panel ([ref]$all)
    $wrap = @($all | Where-Object { $_.TextWrapping -eq 'Wrap' -and $_.Text -and $_.Text.Length -gt 12 -and $_.Visibility -eq 'Visible' })
    $chars = 0; foreach ($w in $wrap) { $chars += $w.Text.Length }
    $hh = 0.0; foreach ($w in $wrap) { $hh += $w.ActualHeight + $w.Margin.Top + $w.Margin.Bottom }
    Write-Output ('---- Tab{0}: 说明性长文本 {1} 段 / {2} 字 / 占高 {3} px（页可用 454） ----' -f $t, $wrap.Count, $chars, [Math]::Round($hh, 1))
    foreach ($w in $wrap) {
        $nm = [string]$w.GetValue([System.Windows.FrameworkElement]::NameProperty)
        $s = $w.Text -replace '\s+', ' '
        if ($s.Length -gt 34) { $s = $s.Substring(0, 34) + '…' }
        Write-Output ('    {0,-16} {1,3}字 h={2,6} | {3}' -f ($(if ($nm) { $nm } else { '(无名)' })), $w.Text.Length, [Math]::Round($w.ActualHeight, 1), $s)
    }
}
Write-Output 'MEASURE-UX2 DONE'

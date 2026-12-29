$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
$c = [System.IO.File]::ReadAllLines($f)

$up = @'
                  $(for ($i = 0; $i -lt $script:ChargerStartPills.Count; $i++) { $v = [int]$script:ChargerStartPills[$i].Id; '<Border x:Name="ChgS' + $i + '" Width="24" Height="15" CornerRadius="7" Background="#FF262A33" Cursor="Hand" Visibility="Collapsed" Canvas.Top="0" ToolTip="充电开始 ' + $v + '%"><TextBlock x:Name="ChgS' + $i + 'T" Text="' + $v + '" FontSize="9.5" Foreground="#FF98A1B3" TextAlignment="Center" VerticalAlignment="Center"/></Border>' })
'@
$dn = @'
                  $(for ($i = 0; $i -lt $script:ChargerStopPills.Count; $i++) { $v = [int]$script:ChargerStopPills[$i].Id; '<Border x:Name="ChgE' + $i + '" Width="24" Height="15" CornerRadius="7" Background="#FF262A33" Cursor="Hand" Visibility="Collapsed" Canvas.Top="29" ToolTip="充电停止 ' + $v + '%"><TextBlock x:Name="ChgE' + $i + 'T" Text="' + $v + '" FontSize="9.5" Foreground="#FF98A1B3" TextAlignment="Center" VerticalAlignment="Center"/></Border>' })
'@

$iS = -1; $iE = -1
for ($i = 0; $i -lt $c.Count; $i++) {
    if ($c[$i] -like '*x:Name="ChgS'' + $i*') { $iS = $i }
    if ($c[$i] -like '*x:Name="ChgE'' + $i*') { $iE = $i }
}
'ChgS 生成行: {0}' -f ($iS + 1)
'ChgE 生成行: {0}' -f ($iE + 1)
if ($iS -lt 0 -or $iE -lt 0) { throw '没找到刻度生成行' }
$c[$iS] = $up.TrimEnd("`r", "`n")
$c[$iE] = $dn.TrimEnd("`r", "`n")
[System.IO.File]::WriteAllLines($f, $c, (New-Object System.Text.UTF8Encoding($true)))

$errs = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
'ClevoHelper.ps1 语法错误: ' + ($errs | Measure-Object).Count
if ($errs) { $errs | Select-Object -First 3 | ForEach-Object { '  L{0}: {1}' -f $_.Extent.StartLineNumber, $_.Message } }

# paint：定位完成后让刻度显示（XAML 默认 Collapsed，避免首帧全叠在左上角）
$p = 'C:\Users\yeguang\DSH\ClevoHelper\src\panel-paint.ps1'
$t = [System.IO.File]::ReadAllText($p)
$hit = 0
foreach ($k in @('ChgS', 'ChgE')) {
    $a = '                $n["' + $k + '$i"].Opacity = $(if ($clickable) { 1.0 } else { 0.3 })'
    if ($t.Contains($a)) {
        $t = $t.Replace($a, ('                $n["' + $k + '$i"].Visibility = ''Visible''' + "`r`n" + $a))
        $hit++
    }
}
'已改 paint 显示语句: {0}/2' -f $hit
[System.IO.File]::WriteAllText($p, $t, (New-Object System.Text.UTF8Encoding($true)))
$errs2 = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($p, [ref]$null, [ref]$errs2)
'panel-paint.ps1 语法错误: ' + ($errs2 | Measure-Object).Count

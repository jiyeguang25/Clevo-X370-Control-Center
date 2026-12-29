$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
$lines = New-Object System.Collections.Generic.List[string]
[System.IO.File]::ReadAllLines($f) | ForEach-Object { $lines.Add($_) }

function PageRange([string]$name) {
    $s = -1; $e = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($s -lt 0 -and $lines[$i] -like ('*<ScrollViewer x:Name="' + $name + '"*')) { $s = $i }
        elseif ($s -ge 0 -and $lines[$i].Trim() -eq '</ScrollViewer>') { $e = $i; break }
    }
    return @($s, $e)
}
function Edit([string]$name, [string]$old, [string]$new) {
    $r = PageRange $name
    if ($r[0] -lt 0) { throw "找不到页 $name" }
    $n = 0
    for ($i = $r[0]; $i -le $r[1]; $i++) {
        if ($lines[$i].Contains($old)) { $lines[$i] = $lines[$i].Replace($old, $new); $n++ }
    }
    '  {0,-8} {1,2} 处  {2} → {3}' -f $name, $n, $old, $new
}

'--- 收紧三页 ---'
Edit 'TabSys' 'Margin="0,0,0,8">' 'Margin="0,0,0,4">'
Edit 'TabSys' 'LineHeight="18"' 'LineHeight="15"'
Edit 'TabSys' 'Margin="0,0,0,6"' 'Margin="0,0,0,3"'
Edit 'TabMisc' '<Grid Margin="0,0,0,9">' '<Grid Margin="0,0,0,7">'
Edit 'TabBatt' 'Margin="0,0,0,8">' 'Margin="0,0,0,4">'

[System.IO.File]::WriteAllLines($f, $lines, (New-Object System.Text.UTF8Encoding($true)))
$errs = $null; [void][System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
'PS 语法错误 {0}' -f ($errs | Measure-Object).Count

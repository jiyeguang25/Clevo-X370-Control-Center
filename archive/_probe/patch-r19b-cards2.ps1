$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
if (-not (Test-Path ($f + '.bak-r19b'))) { Copy-Item $f ($f + '.bak-r19b') -Force }
$c = New-Object System.Collections.Generic.List[string]
[System.IO.File]::ReadAllLines($f) | ForEach-Object { $c.Add($_) }

$open  = '            <Border Background="#FF1E222A" BorderBrush="#FF2B303B" BorderThickness="1" CornerRadius="10" Padding="14,12,14,12" Margin="0,0,0,10">'
$open2 = '              <StackPanel>'
$close2 = '              </StackPanel>'
$close = '            </Border>'

# 1-based 起始/结束行（含）
$jobs = @(
    @{ s = 1473; e = 1478; what = '关于页正文' },
    @{ s = 1404; e = 1406; what = '系统页 AboutInfo' },
    @{ s = 1390; e = 1401; what = '系统页 自启/托盘/检查更新' },
    @{ s = 1285; e = 1321; what = '电池页 充电' },
    @{ s = 1166; e = 1170; what = '设备页 五个开关' }
)

foreach ($j in $jobs) {
    $s0 = $j.s - 1
    $e0 = $j.e - 1
    $head = $c[$s0].Trim()
    $tail = $c[$e0].Trim()
    if ($head -eq '' -or $tail -eq '') { throw ('{0}：首尾行是空行（{1} / {2}）' -f $j.what, $head, $tail) }
    # 从后往前插：先插关闭，再插开始
    $c.Insert($e0 + 1, $close)
    $c.Insert($e0 + 1, $close2)
    $c.Insert($s0, $open2)
    $c.Insert($s0, $open)
    '✔ {0}  行 {1}..{2}  →  首[{3}]  尾[{4}]' -f $j.what, $j.s, $j.e, $head, $tail
}

[System.IO.File]::WriteAllLines($f, $c, (New-Object System.Text.UTF8Encoding($true)))
'新行数 {0}' -f $c.Count
$errs = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
'语法错误 {0}' -f ($errs | Measure-Object).Count
if ($errs) { $errs | Select-Object -First 4 | ForEach-Object { '  L{0}: {1}' -f $_.Extent.StartLineNumber, $_.Message } }

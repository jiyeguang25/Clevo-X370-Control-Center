$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
$c = New-Object System.Collections.Generic.List[string]
[System.IO.File]::ReadAllLines($f) | ForEach-Object { $c.Add($_) }
$i = ($c | Select-String -Pattern 'x:Name="AboutFeatures"').LineNumber   # 1-based
$j = ($c | Select-String -Pattern 'x:Name="AboutDisclaimer"').LineNumber
$s = $i - 2      # 从插入的 <Border> 那行开始
# 定位：1489 是我插的 Border 行
if ($c[$s - 1] -notmatch 'CornerRadius="10"') { throw ('起始行不是卡片行：' + $c[$s - 1]) }
$e = $j + 3      # AboutDisclaimer 之后：</StackPanel></Border> 与页面 StackPanel 收尾
while ($e -lt $c.Count -and $c[$e - 1].Trim() -ne '</StackPanel>') { $e++ }
'替换区间 {0}..{1}' -f $s, $e
for ($k = $s; $k -le $e; $k++) { '  旧 {0}: {1}' -f $k, $c[$k - 1].Trim() }

$new = @'
            </Border>
            <Border Background="#FF1E222A" BorderBrush="#FF2B303B" BorderThickness="1" CornerRadius="10" Padding="14,12,14,12" Margin="0,0,0,10">
              <StackPanel>
                <TextBlock x:Name="AboutFeatures" Foreground="#FF98A1B3" FontSize="11" TextWrapping="Wrap" Text="功能：状态监控 · 电源模式 · 风扇曲线 · 显卡模式 · 键盘灯 · 电池充电上限 · 触控板 / Win / FnLock / 数字键盘 · 托盘菜单 · 开机自启"/>
                <TextBlock x:Name="AboutProto" Foreground="#FF8A93A6" FontSize="10.5" TextWrapping="Wrap" Margin="0,8,0,0" Text="写入经 SetDCHU_Data(121, {值,0,0,子项}) → AcpiBridge.sys → ACPI _DSM；键盘灯另走 HID 的 CC 01 6C R G B 00。"/>
                <TextBlock x:Name="AboutNote" Foreground="#FF98A1B3" FontSize="11" TextWrapping="Wrap" Margin="0,8,0,0" Text="每次写入都从硬件读回校验（状态栏绿色=一致、橙色=不一致）；显卡模式只能重启后生效，本面板只暂存。"/>
                <TextBlock x:Name="AboutDisclaimer" Foreground="#FF8A93A6" FontSize="10" TextWrapping="Wrap" Margin="0,8,0,0" Text="个人自用工具，与蓝天（Clevo）及其代工厂无关；写入协议基于本机实测逆向，换机器不保证可用。"/>
              </StackPanel>
            </Border>
            </StackPanel>
'@
$c.RemoveRange($s - 1, $e - $s + 1)
$c.InsertRange($s - 1, ($new.TrimEnd("`r", "`n") -split "`r?`n"))
[System.IO.File]::WriteAllLines($f, $c, (New-Object System.Text.UTF8Encoding($true)))
'新行数 {0}' -f $c.Count
$errs = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
'PS 语法错误 {0}' -f ($errs | Measure-Object).Count

# XAML 良构性：把 $( ... ) 子表达式抹掉后交给 [xml]
$t = [System.IO.File]::ReadAllText($f)
$a = $t.IndexOf('$xaml = @"'); $b = $t.IndexOf("`r`n`"@", $a)
$x = $t.Substring($a + 10, $b - $a - 10)
$sb = New-Object System.Text.StringBuilder
$depth = 0
for ($k = 0; $k -lt $x.Length; $k++) {
    $ch = $x[$k]
    if ($ch -eq '$' -and $k + 1 -lt $x.Length -and $x[$k + 1] -eq '(') { $depth = 1; $k++; continue }
    if ($depth -gt 0) { if ($ch -eq '(') { $depth++ } elseif ($ch -eq ')') { $depth-- }; continue }
    [void]$sb.Append($ch)
}
$clean = $sb.ToString() -replace 'xmlns:x="[^"]*"', 'xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"'
try { $doc = [xml]$clean; 'XML 合法 ✔ 根={0}' -f $doc.DocumentElement.Name } catch { 'XML 非法：' + $_.Exception.Message }

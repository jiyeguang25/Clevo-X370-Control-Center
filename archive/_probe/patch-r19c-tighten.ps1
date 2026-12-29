$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
$t = [System.IO.File]::ReadAllText($f).Replace("`r`n", "`n")

# ---- 1) 系统页：把「自启/托盘/检查更新」与「本机环境」并成一张卡（两张卡各带 24px 外壳，白白吃掉高度）
$o1 = @'
              </StackPanel>
            </Border>

            <!-- 本机环境：值全部来自真实来源（EXE 自己的时间戳、本次运行的位置、DCHU 真选中的 DLL）。 -->
            <Border Background="#FF1E222A" BorderBrush="#FF2B303B" BorderThickness="1" CornerRadius="10" Padding="14,12,14,12" Margin="0,0,0,10">
              <StackPanel>
            <StackPanel x:Name="AboutInfo">
'@ -replace "`r`n", "`n"
$n1 = @'
              </StackPanel>
            </Border>

            <!-- 本机环境：值全部来自真实来源（EXE 自己的时间戳、本次运行的位置、DCHU 真选中的 DLL）。
                 与上面的开关并成一张卡：这两块都是"程序自己的配置"，分两张卡各带 24px 外壳太贵。 -->
            <StackPanel x:Name="AboutInfo">
'@ -replace "`r`n", "`n"
if ($t.Contains($o1)) { $t = $t.Replace($o1, $n1); '[1] 系统页已并入一张卡' } else { '[1] 未命中（跳过）' }

# ---- 2) 页内卡外壳统一收紧到 14,8,14,8 / 间距 8（只作用于 系统、设备、电池 三段）
foreach ($pairs in @(
        @('Padding="14,12,14,12" Margin="0,0,0,10"', 'Padding="14,8,14,8" Margin="0,0,0,8"'),
        @('Padding="14,10,14,10" Margin="0,10,0,0"', 'Padding="14,8,14,8" Margin="0,0,0,8"'),
        @('Padding="14,9,14,9" Margin="0,0,0,12"', 'Padding="14,8,14,8" Margin="0,0,0,8"'),
        @('Padding="14,10,14,10" Margin="0,6,0,0"', 'Padding="14,8,14,8" Margin="0,0,0,8"')
    )) {
    $cnt = ([regex]::Matches($t, [regex]::Escape($pairs[0]))).Count
    $t = $t.Replace($pairs[0], $pairs[1])
    '  收紧外壳 {0} 处' -f $cnt
}

[System.IO.File]::WriteAllText($f, $t.Replace("`n", "`r`n"), (New-Object System.Text.UTF8Encoding($true)))
$errs = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
'PS 语法错误 {0}' -f ($errs | Measure-Object).Count
if ($errs) { $errs | Select-Object -First 3 | ForEach-Object { '  L{0}: {1}' -f $_.Extent.StartLineNumber, $_.Message } }

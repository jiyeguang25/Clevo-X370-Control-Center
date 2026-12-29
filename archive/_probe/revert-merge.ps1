$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
$t = [System.IO.File]::ReadAllText($f).Replace("`r`n", "`n")

# 回滚上一版「并卡」改动（它把系统页的卡片闭合搞没了），回到"两张独立的卡"
$n1 = @'
              </StackPanel>
            </Border>

            <!-- 本机环境：值全部来自真实来源（EXE 自己的时间戳、本次运行的位置、DCHU 真选中的 DLL）。
                 与上面的开关并成一张卡：这两块都是"程序自己的配置"，分两张卡各带 24px 外壳太贵。 -->
            <StackPanel x:Name="AboutInfo">
'@ -replace "`r`n", "`n"
$o1 = @'
              </StackPanel>
            </Border>

            <!-- 本机环境：值全部来自真实来源（EXE 自己的时间戳、本次运行的位置、DCHU 真选中的 DLL）。 -->
            <Border Background="#FF1E222A" BorderBrush="#FF2B303B" BorderThickness="1" CornerRadius="10" Padding="14,8,14,8" Margin="0,0,0,8">
              <StackPanel>
            <StackPanel x:Name="AboutInfo">
'@ -replace "`r`n", "`n"
if ($t.Contains($n1)) { $t = $t.Replace($n1, $o1); '[回滚] 系统页恢复两张卡' } else { '[回滚] 未命中' }

# 把并卡时多出来的那个 </StackPanel>（AboutInfo 之后）补回去？——先不猜，交给下面的结构体检
[System.IO.File]::WriteAllText($f, $t.Replace("`n", "`r`n"), (New-Object System.Text.UTF8Encoding($true)))
$errs = $null; [void][System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
'PS 语法错误 {0}' -f ($errs | Measure-Object).Count

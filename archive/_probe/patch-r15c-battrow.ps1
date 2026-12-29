# patch-r15c-battrow.ps1 — 修「容量历史」行溢出：左信息 Grid 星列 + 右两个入口靠右，火花线只画最近 8 段
$ErrorActionPreference = 'Stop'
$src = 'C:\Users\yeguang\DSH\ClevoHelper\src'
$ui = Join-Path $src 'ClevoHelper.ps1'
$paint = Join-Path $src 'panel-paint.ps1'
$probe = Join-Path $src '_xaml-probe.ps1'

function Get-Text([string]$p) { [System.IO.File]::ReadAllText($p).Replace("`r`n", "`n") }
function Set-Text([string]$p, [string]$t) { [System.IO.File]::WriteAllText($p, $t, (New-Object System.Text.UTF8Encoding($true))) }
foreach ($f in @($ui, $paint, $probe)) { if (-not (Test-Path ($f + '.bak-r15c'))) { Copy-Item $f ($f + '.bak-r15c') -Force } }

# ---------------- 1) XAML：整行改成 Grid（信息 | 星列 | 两个入口） ----------------
$t = Get-Text $ui
$i0 = $t.IndexOf('<!-- 容量历史：Windows 每周记一次满充容量')
if ($i0 -lt 0) { throw '没找到 容量历史 注释' }
$i1 = $t.IndexOf('</StackPanel>', $i0)
if ($i1 -lt 0) { throw '没找到 容量历史 行的 </StackPanel>' }
$i1 += '</StackPanel>'.Length
$old = $t.Substring($i0, $i1 - $i0)
if ($old -notmatch 'BhDel') { throw '定位到的块里没有 BhDel，停手' }

$new = @'
<!-- 容量历史：Windows 每周记一次满充容量，衰减看得见（循环次数这块电池不报）。
                       左边火花线只画最近 8 段；右边两个入口：生成 ↗ 现跑 powercfg 并打开，删除 直接把报告文件删掉。 -->
                  <Grid Grid.Row="2" Grid.ColumnSpan="2" Margin="0,6,0,0">
                    <Grid.ColumnDefinitions>
                      <ColumnDefinition Width="Auto"/>
                      <ColumnDefinition Width="*"/>
                      <ColumnDefinition Width="Auto"/>
                    </Grid.ColumnDefinitions>
                    <StackPanel Grid.Column="0" Orientation="Horizontal" VerticalAlignment="Center">
                      <TextBlock Text="容量历史 " Foreground="#FF8A93A6" FontSize="11" VerticalAlignment="Center"/>
                      <TextBlock x:Name="BhTrend" Text="--" Foreground="#FFB98BFF" FontSize="10.5" FontFamily="Consolas" VerticalAlignment="Center"/>
                      <TextBlock x:Name="BhTrendTxt" Text="" Foreground="#FF98A1B3" FontSize="11" Margin="7,0,0,0" VerticalAlignment="Center"/>
                    </StackPanel>
                    <StackPanel Grid.Column="2" Orientation="Horizontal" VerticalAlignment="Center">
                      <TextBlock x:Name="BhReport" Text="生成 ↗" Foreground="#FF57B0FF" FontSize="11" VerticalAlignment="Center" Cursor="Hand"/>
                      <TextBlock x:Name="BhDel" Text="删除" Foreground="#FFE38A6F" FontSize="11" Margin="9,0,0,0" VerticalAlignment="Center" Cursor="Hand"/>
                    </StackPanel>
                  </Grid>
'@ -replace "`r`n", "`n"
$t = $t.Substring(0, $i0) + $new + $t.Substring($i1)
Set-Text $ui $t
Write-Host '[1/3] ClevoHelper.ps1  容量历史行改成 Grid（右两个入口贴右）'

# ---------------- 2) paint：最近 8 段 + 去掉「（N 段）」 ----------------
$t = Get-Text $paint
$oldSpark = '                $n.BhTrend.Text = Format-Sparkline $vals'
$newSpark = @'
                # 只画最近 8 段：全画会把这一行撑爆（10 段时「删除」被挤出卡片外，截图里只剩一条红边）
                $tail = [double[]]@($vals | Select-Object -Last 8)
                $n.BhTrend.Text = Format-Sparkline $tail
'@ -replace "`r`n", "`n"
if (-not $t.Contains($oldSpark)) { throw 'paint: 没找到 Format-Sparkline 调用' }
$t = $t.Replace($oldSpark, $newSpark.TrimEnd("`n"))
$oldTxt = "                `$n.BhTrendTxt.Text = ('{0:N1}% → {1:N1}%（{2} 段）' -f `$vals[0], `$vals[`$vals.Count - 1], `$vals.Count)"
$newTxt = "                `$n.BhTrendTxt.Text = ('{0:N1}% → {1:N1}%' -f `$tail[0], `$tail[`$tail.Count - 1])"
if (-not $t.Contains($oldTxt)) { throw 'paint: 没找到 BhTrendTxt 赋值' }
$t = $t.Replace($oldTxt, $newTxt)
Set-Text $paint $t
Write-Host '[2/3] panel-paint.ps1  火花线取最近 8 段、文案去掉段数'

# ---------------- 3) 探针样例：损耗是数字、趋势文案同步 ----------------
$t = Get-Text $probe
$t = $t.Replace("'BhTrend' = '█▇▃▃▃▃▃▃▂▁'; 'BhTrendTxt' = '96.5% → 88.6%（10 段）'", "'BhTrend' = '█▇▃▃▃▂▁'; 'BhTrendTxt' = '91.8% → 88.6%'")
$t = $t.Replace("'BhHealth' = '88.6 %'; 'BhCycles' = '2024-06'", "'BhHealth' = '88.6 %'; 'BhCycles' = '11.4 %'")
Set-Text $probe $t
Write-Host '[3/3] _xaml-probe.ps1  样例值同步（损耗 11.4 %、火花线 7 段）'

Write-Host '--- 语法检查 ---'
foreach ($f in @('ClevoHelper.ps1', 'panel-paint.ps1', '_xaml-probe.ps1')) {
    $errs = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile((Join-Path $src $f), [ref]$null, [ref]$errs)
    '{0,-20} 错误 {1}' -f $f, ($errs | Measure-Object).Count
    if ($errs) { $errs | Select-Object -First 3 | ForEach-Object { '   ' + $_.Message } }
}
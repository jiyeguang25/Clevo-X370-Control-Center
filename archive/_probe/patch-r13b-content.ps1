# 第十三轮内容改造：灯效去裁→重分配、性能去重复、设备补现成数据、关于加协议说明
$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
$p = 'C:\Users\yeguang\DSH\ClevoHelper\src\panel-paint.ps1'
foreach ($x in @($f, $p)) { if (-not (Test-Path ($x + '.bak-r13b'))) { Copy-Item $x ($x + '.bak-r13b') } }
$t = [System.IO.File]::ReadAllText($f, [System.Text.Encoding]::UTF8).Replace("`r`n", "`n")
function Must($hay, $needle, $what) { if (-not $hay.Contains($needle)) { throw "锚点缺失：$what" } }

# ---------- 1) 灯效页：删掉 3 行静态卡（底部被裁 8.3px 的元凶），改为两段轻量说明 ----------
$old = @'
            <!-- 灯效页原来只有五行药丸 + 色盘，下面空一大块。这张卡是静态说明：
                 讲清键盘灯为什么能控、为什么没有软件回读，省得用户以为没生效。 -->
            <Border Background="#FF1E222A" BorderBrush="#FF2B303B" BorderThickness="1" CornerRadius="10" Padding="13,9,14,9" Margin="0,10,0,0">
              <StackPanel>
                <TextBlock Text="这条路" Foreground="#FF8A93A6" FontSize="10.5" Margin="0,0,0,5"/>
                <TextBlock Foreground="#FF8A93A6" FontSize="10.5" TextWrapping="Wrap" Margin="0,0,0,3"
                           Text="· 键盘灯独立于 EC：走 HID 设备 VID_048D / PID_8910（ITE 829x），不经过 DCHU"/>
                <TextBlock Foreground="#FF8A93A6" FontSize="10.5" TextWrapping="Wrap" Margin="0,0,0,3"
                           Text="· 7 字节命令：CC 01 6C R G B 00 —— 改色只发这一帧，不动其它设置"/>
                <TextBlock Foreground="#FF8A93A6" FontSize="10.5" TextWrapping="Wrap"
                           Text="· 没有软件回读：灯亮没亮只能看键盘，面板只用 AppSettings 副本核对"/>
              </StackPanel>
            </Border>            <TextBlock x:Name="KbHint" Foreground="#FF98A1B3" FontSize="11"
                       Text="$script:KbHintBase" TextWrapping="Wrap"/>
            </StackPanel>           </ScrollViewer>
'@
$new = @'
            <TextBlock x:Name="KbHint" Foreground="#FF98A1B3" FontSize="11"
                       Text="$script:KbHintBase" TextWrapping="Wrap"/>
            <TextBlock x:Name="LedProto" Foreground="#FF8A93A6" FontSize="10.5" TextWrapping="Wrap" Margin="0,8,0,0"
                       Text="· 写入帧 CC 01 6C R G B 00（7 字节，只改颜色不动其它设置）；灯亮没亮没有软件回读，面板用 AppSettings 副本核对。"/>
            <TextBlock x:Name="LedScene" Foreground="#FF8A93A6" FontSize="10.5" TextWrapping="Wrap" Margin="0,6,0,0"
                       Text="· 场景「游戏 / 安静」会把灯色一起切过去；在本页改过颜色后，场景高亮会自动熄灭。"/>
            </StackPanel>
          </ScrollViewer>
'@
Must $t $old '灯效页静态卡+KbHint'
$t = $t.Replace($old, $new)

# ---------- 2) 性能页：删 CustHint（stepper 语义已进 CurveHealth 提示），补 EC 执行顺序两行 ----------
$lines2 = $t -split "`n"
$keep = New-Object System.Collections.Generic.List[string]
$removed = 0
foreach ($L in $lines2) {
    if ($L -like '*x:Name="CustHint"*') { $removed++; continue }
    $keep.Add($L)
}
if ($removed -ne 1) { throw "CustHint 行匹配数=$removed（应为 1）" }
$t = ($keep -join "`n")
$old2b = '            <TextBlock x:Name="RevertHint" Foreground="#FF98A1B3" FontSize="10.5" TextWrapping="Wrap" Margin="2,8,0,0"'
Must $t $old2b 'RevertHint'
$add2 = @'
            <TextBlock x:Name="PerfProto" Foreground="#FF8A93A6" FontSize="10.5" TextWrapping="Wrap" Margin="0,8,0,0"
                       Text="· 当前生效里「电源 / 风扇 / 显卡」是回读值，不是面板记的账；任一被外部改掉，这里立刻跟着变。"/>
            <TextBlock x:Name="PerfScene" Foreground="#FF8A93A6" FontSize="10.5" TextWrapping="Wrap" Margin="0,6,0,0"
                       Text="· 风扇节点 2/3 的自定义曲线写进 EC 后，节点 1（CPU/GPU 联调）仍由风扇模式决定。"/>
'@
$t = $t.Replace($old2b, $add2 + '            ' + $old2b)

# ---------- 3) 设备页：补「处理器 / 内存总量」两行（SysInfo 里现成、从未显示过） ----------
$old3 = '    <StackPanel x:Name="DevInfo">'
if (-not $t.Contains($old3)) { $old3 = '<StackPanel x:Name="DevInfo">' }
Must $t $old3 'DevInfo'
$t = $t.Replace($old3, @'
<StackPanel x:Name="DevInfo">
              <Grid Margin="0,0,0,4">
                <Grid.ColumnDefinitions><ColumnDefinition Width="76"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                <TextBlock Text="处理器" Foreground="#FF98A1B3" FontSize="11" VerticalAlignment="Center"/>
                <TextBlock x:Name="Dev_Cpu" Grid.Column="1" Text="--" Foreground="#FFD7DCE6" FontSize="11.5"
                           FontFamily="Consolas" TextTrimming="CharacterEllipsis"/>
              </Grid>
              <Grid Margin="0,0,0,4">
                <Grid.ColumnDefinitions><ColumnDefinition Width="76"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                <TextBlock Text="内存总量" Foreground="#FF98A1B3" FontSize="11" VerticalAlignment="Center"/>
                <TextBlock x:Name="Dev_Ram" Grid.Column="1" Text="--" Foreground="#FFD7DCE6" FontSize="11.5"
                           FontFamily="Consolas" TextTrimming="CharacterEllipsis"/>
              </Grid>
'@.TrimStart("`n"))

# ---------- 4) 关于页：加一行写入协议说明（从灯效页搬来，不丢信息） ----------
$old4 = '            <TextBlock x:Name="AboutNote" Foreground="#FF98A1B3" FontSize="11" TextWrapping="Wrap" Margin="0,8,0,0"'
Must $t $old4 'AboutNote'
$add4 = @'
            <TextBlock x:Name="AboutProto" Foreground="#FF8A93A6" FontSize="10.5" TextWrapping="Wrap" Margin="0,8,0,0"
                       Text="写入帧：CE 01 6C R G B 00；电源 EF 00 35 12 00 03；风扇 ED 00 01 05 2B 01（最后两字节是占空比）。"/>
'@
$t = $t.Replace($old4, $add4 + '            ' + $old4)

# ---------- 5) $names 登记 ----------
$old5 = "'KbHint', 'MiscHint',"
Must $t $old5 '$names KbHint/MiscHint'
$t = $t.Replace($old5, "'KbHint', 'MiscHint', 'LedProto', 'LedScene', 'PerfProto', 'PerfScene', 'AboutProto', 'Dev_Cpu', 'Dev_Ram',")

[System.IO.File]::WriteAllText($f, $t.Replace("`n", "`r`n"), (New-Object System.Text.UTF8Encoding($true)))

# ---------- 6) panel-paint.ps1：设备页两行赋值 + 概览内存空态 ----------
$q = [System.IO.File]::ReadAllText($p, [System.Text.Encoding]::UTF8).Replace("`r`n", "`n")
if ($q.Contains('$n.Dev_Ram.Text')) { Write-Host 'paint 已改过，跳过' }
else {
    $anchor = '$n.DevTp.Text ='
    $i = $q.IndexOf($anchor)
    if ($i -lt 0) { throw '锚点缺失：DevTp 赋值' }
    $eol = $q.IndexOf("`n", $i)
    $ins = "`n" + '        $n.Dev_Cpu.Text = $(if ($script:SysInfo.Cpu) { [string]$script:SysInfo.Cpu } else { ''--'' })' + "`n" +
           '        $n.Dev_Ram.Text = $(if ($script:SysInfo.RamGB -gt 0) { ''{0:N0} GB'' -f $script:SysInfo.RamGB } else { ''--'' })'
    $q = $q.Substring(0, $eol) + $ins + $q.Substring($eol)
}
if ($q.Contains('$n.MemPct.Text = ''%''')) { $q = $q.Replace('$n.MemPct.Text = ''%''', '$n.MemPct.Text = ''''') ; Write-Host 'MemPct 空态已修' }
elseif ($q.Contains("MemPct.Text = '%'")) { Write-Host 'MemPct 写法不同，跳过' }
[System.IO.File]::WriteAllText($p, $q.Replace("`n", "`r`n"), (New-Object System.Text.UTF8Encoding($true)))
Write-Host 'patch-r13b 完成'

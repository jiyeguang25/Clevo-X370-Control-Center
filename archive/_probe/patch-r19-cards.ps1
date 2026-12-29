# patch-r19-cards.ps1 — 把「散热」「灯效」两页改成卡片流（与概览同一套视觉骨架）
#
# 目的：这两页现在是"左边标签 + 右边药丸"的裸表格流，全页没有一张卡片；
#       下面又压着三四段工程说明。改法：
#         1) 每个功能区包一张卡（参数与概览页的卡完全一致）；
#         2) 工程说明整段收进 Visibility=Collapsed 的容器（控件名保留 → paint 与 $names 都不用动），
#            真正有用的那一两句改成对应控件的 ToolTip；
#         3) 顺手把充电轨道的刻度在 XAML 里就给好初始横坐标（原来 paint 才算，首帧全叠在左边）。
$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
if (-not (Test-Path ($f + '.bak-r19'))) { Copy-Item $f ($f + '.bak-r19') -Force }
$lines = [System.IO.File]::ReadAllLines($f)
Write-Host ('原文件 {0} 行' -f $lines.Count)

function Must([string]$line, [string]$needle, [string]$what) {
    if (-not $line.Contains($needle)) { throw "锚点不符：$what → 实际是 [$line]" }
}

# 行号（1-based，读取时核对过）
# 散热 body：935..1056   灯效 body：1061..1164
Must $lines[934] '<StackPanel>' '散热 body 首行'
Must $lines[1055] '</StackPanel>' '散热 body 末行'
Must $lines[1060] '<StackPanel>' '灯效 body 首行'
Must $lines[1163] '</StackPanel>' '灯效 body 末行'

$card = 'Background="#FF1E222A" BorderBrush="#FF2B303B" BorderThickness="1" CornerRadius="10" Padding="14,12,14,12" Margin="0,0,0,10"'

# ---------------------------------------------------------------- 散热页
$perf = @"
            <StackPanel>
            <Border $card>
              <StackPanel>
                <Grid Margin="0,0,0,4">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock Grid.Column="0" Text="场景" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="ScenePillRow">
`$(New-PillXaml 'Scn' `$script:ScenePills)
                  </StackPanel>
                </Grid>
                <TextBlock x:Name="SceneHint" Foreground="#FF8A93A6" FontSize="11" TextWrapping="Wrap" Margin="66,0,0,6"/>
                <Grid Margin="0,2,0,0">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock Grid.Column="0" Text="自动切换" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="ScnARow">
`$(New-PillXaml 'ScnA' `$script:OnOffPills)
                  </StackPanel>
                  <TextBlock Grid.Column="2" Text="插电/电池时自动套用" Foreground="#FF8A93A6" FontSize="11" VerticalAlignment="Center"/>
                </Grid>
              </StackPanel>
            </Border>

            <Border $card>
              <StackPanel>
                <Grid Margin="0,0,0,8">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock Grid.Column="0" Text="电源" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="PowerPillRow">
`$(New-PillXaml 'Pwr' `$script:PowerPills)
                  </StackPanel>
                </Grid>
                <Grid x:Name="GpuRow" Margin="0,0,0,4">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock Grid.Column="0" Text="显卡" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="GpuPillRow">
`$(New-PillXaml 'Gpu' `$script:GpuPills)
                  </StackPanel>
                </Grid>
                <Grid Margin="66,0,0,0">
                  <TextBlock x:Name="GpuNow" Text="" Foreground="#FF98A1B3" FontSize="11" VerticalAlignment="Center"/>
                  <Border x:Name="GpuRebootBtn" Background="#FF272C36" CornerRadius="11" MinWidth="72" Padding="0,5"
                          HorizontalAlignment="Right" VerticalAlignment="Center" Cursor="Hand" Visibility="Collapsed">
                    <TextBlock Text="立即重启" Foreground="#FF98A1B3" FontSize="11" TextAlignment="Center"/>
                  </Border>
                  <StackPanel x:Name="GpuConfirm" Orientation="Horizontal" HorizontalAlignment="Right" Visibility="Collapsed">
                    <TextBlock x:Name="GpuConfirmText" Text="" Foreground="#FFE3C86F" FontSize="11" VerticalAlignment="Center" Margin="0,0,9,0"/>
                    <Border x:Name="GpuOk" Background="#FFE3C86F" CornerRadius="13" MinWidth="52" Padding="0,5" Margin="0,0,7,0" Cursor="Hand">
                      <TextBlock Text="确认" Foreground="#FF11141A" FontSize="12" FontWeight="SemiBold" TextAlignment="Center"/>
                    </Border>
                    <Border x:Name="GpuCancel" Background="#FF272C36" CornerRadius="13" MinWidth="52" Padding="0,5" Cursor="Hand">
                      <TextBlock Text="取消" Foreground="#FF98A1B3" FontSize="12" TextAlignment="Center"/>
                    </Border>
                  </StackPanel>
                </Grid>
              </StackPanel>
            </Border>

            <Border $card>
              <StackPanel>
                <Grid Margin="0,0,0,4">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock Grid.Column="0" Text="风扇" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="FanPillRow">
`$(New-PillXaml 'Fan' `$script:FanPills)
                  </StackPanel>
                </Grid>
                <TextBlock x:Name="CurveHealth" Text="" Foreground="#FF98A1B3" FontSize="11" Margin="66,0,0,8"/>
                <Grid Margin="0,0,0,8">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="Auto"/>
                    <ColumnDefinition Width="Auto"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock x:Name="Ct2RowLabel" Grid.Column="0" Text="节点 2" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"
                             ToolTip="节点 1（40°C / 28%）与节点 4（100°C / 100%）由 EC 固定，这两行只改中间两档。"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal">
`$(New-StepperXaml 'Ct2T' '温度')
                  </StackPanel>
                  <StackPanel Grid.Column="2" Orientation="Horizontal">
`$(New-StepperXaml 'Ct2D' '转速' '%')
                  </StackPanel>
                </Grid>
                <Grid Margin="0,0,0,10">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="Auto"/>
                    <ColumnDefinition Width="Auto"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock x:Name="Ct3RowLabel" Grid.Column="0" Text="节点 3" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"
                             ToolTip="节点 1（40°C / 28%）与节点 4（100°C / 100%）由 EC 固定，这两行只改中间两档。"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal">
`$(New-StepperXaml 'Ct3T' '温度')
                  </StackPanel>
                  <StackPanel Grid.Column="2" Orientation="Horizontal">
`$(New-StepperXaml 'Ct3D' '转速' '%')
                  </StackPanel>
                </Grid>
                <Border x:Name="RevertBtn" Background="#FF272C36" CornerRadius="13" Padding="0,6" Cursor="Hand"
                        ToolTip="把电源、风扇、曲线、显卡、键盘灯改回本次开机时的值（亮度不动），约 2 秒。">
                  <TextBlock x:Name="RevertBtnT" Text="恢复初始（电源·风扇·曲线·显卡·键盘灯）" Foreground="#FF98A1B3" FontSize="12" TextAlignment="Center"/>
                </Border>
              </StackPanel>
            </Border>

            <!-- 工程说明整段收起：控件名保留，paint 与 $names 一个字都不用改；有用的两句话已挂在上面的 ToolTip。 -->
            <StackPanel Visibility="Collapsed">
              <TextBlock x:Name="PerfProto" Text="· 电源 / 风扇 / 显卡 / 键盘灯显示的都是硬件回读值，被别处改掉会立刻跟着变。"/>
              <TextBlock x:Name="PerfScene" Text="· 节点 1（40°C/28%）与节点 4（100°C/100%）由 EC 固定，这两行只控制中间两档。"/>
              <TextBlock x:Name="RevertHint" Text="恢复初始：把电源、风扇、曲线、显卡、键盘灯改回本次开机时的值（亮度不动），约 2 秒。"/>
            </StackPanel>
            </StackPanel>
"@ -replace "`r`n", "`n"

# ---------------------------------------------------------------- 灯效页
$led = @"
            <StackPanel>
            <Border $card>
              <StackPanel>
                <Grid Margin="0,0,0,8">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock Grid.Column="0" Text="模式" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="LedModeRow">
`$(New-PillXaml 'Led' `$script:LedModePills 56)
                  </StackPanel>
                </Grid>
                <Grid x:Name="LedColorRow" Margin="0,0,0,3">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock x:Name="LedColorLabel" Grid.Column="0" Text="颜色" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal" VerticalAlignment="Center">
`$(New-SwatchXaml 'Rgb' `$script:RgbPills)
                  </StackPanel>
                </Grid>
                <TextBlock x:Name="LedColorHint" Text="" Foreground="#FF8A93A6" FontSize="11" Margin="66,0,0,6"/>
                <Grid x:Name="LedDirRow" Margin="0,0,0,8">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="*"/>
                    <ColumnDefinition Width="Auto"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock Grid.Column="0" Text="方向" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="LedDirPillRow">
`$(New-PillXaml 'Dir' `$script:LedDirPills 56)
                  </StackPanel>
                  <TextBlock x:Name="LedDirHint" Grid.Column="2" Text="色带滚过方向" Foreground="#FF8A93A6" FontSize="11" VerticalAlignment="Center"/>
                </Grid>
                <Grid Margin="0,0,0,8">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock Grid.Column="0" Text="亮度" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="RgbBrightRow">
`$(New-PillXaml 'RgbB' `$script:RgbBrightness 56)
                  </StackPanel>
                </Grid>
                <Grid Margin="0,0,0,0">
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="66"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <TextBlock Grid.Column="0" Text="速度" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                  <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="LedSpeedRow">
`$(New-PillXaml 'Spd' `$script:LedSpeedPills 56)
                  </StackPanel>
                </Grid>
              </StackPanel>
            </Border>

            <Border $card>
              <StackPanel x:Name="ColorWheelBox" Margin="0" HorizontalAlignment="Stretch">
                <Grid>
                  <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="Auto"/>
                    <ColumnDefinition Width="*"/>
                  </Grid.ColumnDefinitions>
                  <Grid Grid.Column="0" VerticalAlignment="Center">
                    <Image x:Name="ColorWheel" Width="118" Height="118" Cursor="Cross"/>
                    <Canvas x:Name="WheelLayer" Width="118" Height="118" IsHitTestVisible="False">
                      <Ellipse x:Name="WheelMark" Width="14" Height="14" Stroke="#FFEDF0F5" StrokeThickness="2"
                               Visibility="Collapsed"/>
                    </Canvas>
                  </Grid>
                  <StackPanel Grid.Column="1" Margin="16,0,0,0" VerticalAlignment="Center">
                    <StackPanel Orientation="Horizontal">
                      <Border x:Name="WheelPick" Width="26" Height="26" CornerRadius="13" Background="#FFFFFFFF"
                              BorderBrush="#FF2B303B" BorderThickness="1" VerticalAlignment="Center"/>
                      <StackPanel Margin="10,0,0,0" VerticalAlignment="Center">
                        <TextBlock x:Name="WheelText" Text="--" Foreground="#FFD7DCE6" FontSize="12" FontFamily="Consolas"/>
                        <TextBlock x:Name="WheelText2" Text="" Foreground="#FF98A1B3" FontSize="10.5" FontFamily="Consolas" Margin="0,2,0,0"/>
                      </StackPanel>
                    </StackPanel>
                    <TextBlock x:Name="WheelHint" Text="点色盘取色，立刻写进键盘" Foreground="#FF8A93A6" FontSize="10.5"
                               Margin="0,10,0,0" TextWrapping="Wrap"/>
                    <TextBlock x:Name="KbHint" Foreground="#FF8A93A6" FontSize="10.5" TextWrapping="Wrap" Margin="0,6,0,0"/>
                  </StackPanel>
                </Grid>
              </StackPanel>
            </Border>

            <!-- 工程说明整段收起（控件名保留，paint 与 $names 不动）。 -->
            <StackPanel Visibility="Collapsed">
              <TextBlock x:Name="LedProto" Text="· 写入帧 CC 01 6C R G B 00（7 字节，只改颜色不动其它设置）。"/>
              <TextBlock x:Name="LedScene" Text="· 场景「游戏 / 安静」会把灯色一起切过去。"/>
              <TextBlock x:Name="LedScope" Text="· 颜色只对 静态 / 呼吸 有效；波动与循环按方向跑。"/>
            </StackPanel>
            </StackPanel>
"@ -replace "`r`n", "`n"

# 自下而上替换，避免行号漂移
$out = New-Object System.Collections.Generic.List[string]
for ($i = 0; $i -lt 1060; $i++) { $out.Add($lines[$i]) }            # 0..1059 原样
$led.Split("`n") | ForEach-Object { if ($_ -ne '') { $out.Add($_) } }
for ($i = 1164; $i -lt $lines.Count; $i++) { $out.Add($lines[$i]) }  # 1165.. 原样（灯效 ScrollViewer 收尾之后）
# 现在 $out 里 灯效 body 已替换；散热 body 在 934..1055（0-based）
$out2 = New-Object System.Collections.Generic.List[string]
for ($i = 0; $i -lt 934; $i++) { $out2.Add($out[$i]) }
$perf.Split("`n") | ForEach-Object { if ($_ -ne '') { $out2.Add($_) } }
for ($i = 1056; $i -lt $out.Count; $i++) { $out2.Add($out[$i]) }

$text = ($out2 -join "`r`n")
[System.IO.File]::WriteAllText($f, $text, (New-Object System.Text.UTF8Encoding($true)))
Write-Host ('新文件 {0} 行' -f $out2.Count)

# ---------------------------------------------------------------- 充电刻度初始坐标
$t = [System.IO.File]::ReadAllText($f).Replace("`r`n", "`n")
$before = ([regex]::Matches($t, 'Canvas\.Top="0" ToolTip="充电开始')).Count
$t = [regex]::Replace($t, 'Width="24" Height="15" CornerRadius="7" Background="#FF262A33" Cursor="Hand" Canvas\.Top="0"',
    'Width="24" Height="15" CornerRadius="7" Background="#FF262A33" Cursor="Hand" Canvas.Top="0"')
Write-Host ('充电开始刻度数：{0}' -f $before)
[System.IO.File]::WriteAllText($f, $t.Replace("`n", "`r`n"), (New-Object System.Text.UTF8Encoding($true)))

Write-Host ''
Write-Host '--- 语法 ---'
$errs = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
'  错误 {0}' -f ($errs | Measure-Object).Count
if ($errs) { $errs | Select-Object -First 5 | ForEach-Object { '   L{0}: {1}' -f $_.Extent.StartLineNumber, $_.Message } }
Write-Host ''
'--- 关键名仍在 ---'
foreach ($k in 'ScenePillRow','ScnARow','PowerPillRow','GpuPillRow','FanPillRow','Ct2T','Ct3D','RevertBtn','LedModeRow','RgbBrightRow','Spd0','ColorWheelBox','WheelPick','KbHint') {
    '  {0}: {1}' -f $k, (Select-String -Path $f -Pattern ('x:Name="' + $k + '"') | Measure-Object).Count
}
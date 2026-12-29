# patch-r18-chgbar.ps1 — 自定义充电：11 颗药丸 → 一根轨道 + 上排/下排刻度
#
# 设计依据（专家团三份报告的收敛结论）：
#   * UX Architect：EC 的两个候选集**不相等**（开始 {40,50,60,70,80,95}、停止 {60,70,80,90,100}），
#     单排并集 8 点会造出两个哑点（90 只能当停止、95 只能当开始），必须加文字解释；
#     改成"上排 = 开始、下排 = 停止"后**位置即角色**，零判定、零歧义，而且能复用既有控件的名字。
#   * Frontend：必须用 Canvas（刻度间距不等，等宽列会画出一把撒谎的尺子）；删控件要同时改
#     XAML / $names / paint / panel-selftest 接线清单 / 自检第 47 步，漏一处是"整页静默不刷新"。
#   * Prototyper：拖动与点击都成立，但拖动要在重画时屏蔽回写（亮度滑块那套三件套），收益为零；
#     用户原话就是"点击两个节点"，所以只做点击。
#
# 因此本补丁**保留** `ChgS0..5` / `ChgE0..4` 十一个控件名（连线清单一字不改），只换它们的形状与位置，
# 并且把 `ChgStartRow`/`ChgStopRow` 两个药丸行容器和 `ChargerHint` 那行说明去掉。
$ErrorActionPreference = 'Stop'
$src = 'C:\Users\yeguang\DSH\ClevoHelper\src'
$ui = Join-Path $src 'ClevoHelper.ps1'
$pt = Join-Path $src 'panel-paint.ps1'

function Get-Text([string]$p) { [System.IO.File]::ReadAllText($p).Replace("`r`n", "`n") }
function Set-Text([string]$p, [string]$t) { [System.IO.File]::WriteAllText($p, $t, (New-Object System.Text.UTF8Encoding($true))) }
foreach ($p in @($ui, $pt)) { if (-not (Test-Path ($p + '.bak-r18'))) { Copy-Item $p ($p + '.bak-r18') -Force } }
function Must([string]$hay, [string]$needle, [string]$what) {
    if (-not $hay.Contains($needle)) { throw "锚点缺失：$what" }
}

# ================================================================ 1) XAML
$t = Get-Text $ui
$old = @'
            <!-- 电池充电：原厂三选一。自定义时才显示阈值行（和键盘灯的颜色行同一个做法：
                 控件只在真的有用的时候出现，不用一排放着灰按钮）。 -->
            <Grid Margin="0,0,0,4">
              <Grid.ColumnDefinitions>
                <ColumnDefinition Width="66"/>
                <ColumnDefinition Width="*"/>
              </Grid.ColumnDefinitions>
              <TextBlock Grid.Column="0" Text="电池充电" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
              <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="ChargerRow">
$(New-PillXaml 'Chg' $script:ChargerPills 74)
              </StackPanel>
            </Grid>
            <TextBlock x:Name="ChargerHint" Text="" Foreground="#FF8A93A6" FontSize="11" Margin="66,0,0,8"/>

            <!-- 自定义阈值行**常驻**（用户要求）：不管当前是哪个档都看得见，
                 但只有选中「自定义」时可选中；其它档位下变暗且点不动（和风扇节点行同一个做法）。
                 这样"自定义里有什么"一眼可见，也不会出现"点开了又收回去"。 -->
            <StackPanel x:Name="ChargerCustom">
              <Grid Margin="0,0,0,8">
                <Grid.ColumnDefinitions>
                  <ColumnDefinition Width="66"/>
                  <ColumnDefinition Width="*"/>
                </Grid.ColumnDefinitions>
                <TextBlock Grid.Column="0" Text="充电开始" x:Name="ChgStartLabel" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="ChgStartRow">
$(New-PillXaml 'ChgS' $script:ChargerStartPills 32)
                </StackPanel>
              </Grid>
              <Grid Margin="0,0,0,9">
                <Grid.ColumnDefinitions>
                  <ColumnDefinition Width="66"/>
                  <ColumnDefinition Width="*"/>
                </Grid.ColumnDefinitions>
                <TextBlock Grid.Column="0" Text="充电停止" x:Name="ChgStopLabel" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="ChgStopRow">
$(New-PillXaml 'ChgE' $script:ChargerStopPills 32)
                </StackPanel>
              </Grid>
            </StackPanel>
'@ -replace "`r`n", "`n"
Must $t $old 'XAML 充电三选一 + 两行药丸'

# $names 里保留 ChgS*/ChgS*T、ChgE*/ChgE*T（下限刻度用得到），所以这里既要建 Border 也要建里面的 TextBlock
$tickUp = ''
$i = 0
foreach ($p in $script:ChargerStartPills) { }
$new = @'
            <!-- 电池充电：原厂三选一 + 一条「充电窗口」轨道。
                 轨道上两排刻度：**上排 = 充电开始**（EC 给的 start 候选），**下排 = 充电停止**（stop 候选）。
                 两个候选集不相等（本机 6 个 vs 5 个），所以不做"一排到底 + 猜这一点该改哪端"——
                 位置即角色：点上排只会设开始、点下排只会设停止，既不会点错，也点不出 开始 ≥ 停止
                 （非法的那一颗直接置灰不可点，规则和原来 11 颗药丸完全一样）。
                 横坐标按真实百分比线性落位：40→50 是 10、90→95 是 5，等宽列会画出一把撒谎的尺子。 -->
            <Grid Margin="0,0,0,4">
              <Grid.ColumnDefinitions>
                <ColumnDefinition Width="66"/>
                <ColumnDefinition Width="*"/>
              </Grid.ColumnDefinitions>
              <TextBlock Grid.Column="0" Text="电池充电" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
              <StackPanel Grid.Column="1" Orientation="Horizontal" x:Name="ChargerRow">
$(New-PillXaml 'Chg' $script:ChargerPills 74)
              </StackPanel>
            </Grid>

            <!--
            充电窗口**常驻**，但只有自定义档可点（和风扇节点行同一套做法：看得见、点不动）。
            原来这里还有一行 ChargerHint 写"EC：70% 起 / 80% 停 · 点自定义可改阈值"，
            那句话现在就在右上角读数里（选择值 → 轨道上的两颗亮点），留着就是同一件事说两遍。
            下方 ChgEffect 是"还差多少充满"的人话，数据全部来自已有字段（不新增采样）。 -->
            <StackPanel x:Name="ChargerCustom">
              <Grid Margin="0,0,0,3">
                <Grid.ColumnDefinitions>
                  <ColumnDefinition Width="66"/>
                  <ColumnDefinition Width="*"/>
                </Grid.ColumnDefinitions>
                <TextBlock Grid.Column="0" x:Name="ChgStartLabel" Text="充电窗口" Foreground="#FF98A1B3" FontSize="12" VerticalAlignment="Center"/>
                <TextBlock Grid.Column="1" x:Name="ChgStopLabel" Text="--" Foreground="#FFD7DCE6" FontFamily="Consolas" FontSize="11.5"
                           HorizontalAlignment="Right" VerticalAlignment="Center"/>
              </Grid>
              <Grid x:Name="ChgTrackBox" Height="44" Margin="66,2,0,0">
                <Canvas x:Name="ChgNodes">
                  <Border x:Name="ChgTrack" Width="396" Height="8" CornerRadius="4" Background="#FF262A33" Canvas.Left="8" Canvas.Top="18"/>
                  <Border x:Name="ChgSpan" Width="0" Height="8" CornerRadius="4" Background="#FF57B0FF" Canvas.Left="8" Canvas.Top="18"/>
$(for ($i = 0; $i -lt $script:ChargerStartPills.Count; $i++) { $v = [int]$script:ChargerStartPills[$i].Id; $sb = New-Object System.Text.StringBuilder; [void]$sb.Append('                  <Border x:Name="ChgS' + $i + '" Width="24" Height="15" CornerRadius="7" Background="#FF262A33" Cursor="Hand" Canvas.Top="0" ToolTip="充电开始 ' + $v + '%：低于这个值才充"><TextBlock x:Name="ChgS' + $i + 'T" Text="' + $v + '" FontSize="9.5" Foreground="#FF98A1B3" TextAlignment="Center" VerticalAlignment="Center"/></Border>'); $sb.ToString() })
$(for ($i = 0; $i -lt $script:ChargerStopPills.Count; $i++) { $v = [int]$script:ChargerStopPills[$i].Id; $sb = New-Object System.Text.StringBuilder; [void]$sb.Append('                  <Border x:Name="ChgE' + $i + '" Width="24" Height="15" CornerRadius="7" Background="#FF262A33" Cursor="Hand" Canvas.Top="29" ToolTip="充电停止 ' + $v + '%：到这个值就停"><TextBlock x:Name="ChgE' + $i + 'T" Text="' + $v + '" FontSize="9.5" Foreground="#FF98A1B3" TextAlignment="Center" VerticalAlignment="Center"/></Border>'); $sb.ToString() })
                  <Border x:Name="ChgStartNode" Width="8" Height="8" CornerRadius="4" Background="#FF57B0FF" Canvas.Top="18" IsHitTestVisible="False"/>
                  <Border x:Name="ChgEndNode" Width="8" Height="8" CornerRadius="4" Background="#FFB98BFF" Canvas.Top="18" IsHitTestVisible="False"/>
                </Canvas>
              </Grid>
              <TextBlock x:Name="ChgEffect" Text="" Foreground="#FF8A93A6" FontSize="10.5" Margin="66,2,0,0" TextTrimming="CharacterEllipsis"/>
            </StackPanel>
'@ -replace "`r`n", "`n"
$t = $t.Replace($old, $new)

# ================================================================ 2) $names
$o = "    'ChargerRow', 'ChargerHint', 'ChargerCustom', 'ChgStartRow', 'ChgStopRow', 'ChgStartLabel', 'ChgStopLabel',"
Must $t $o '$names 充电行'
$t = $t.Replace($o, "    'ChargerRow', 'ChargerCustom', 'ChgStartLabel', 'ChgStopLabel'," + "`n" +
    "    'ChgTrackBox', 'ChgTrack', 'ChgSpan', 'ChgNodes', 'ChgStartNode', 'ChgEndNode', 'ChgEffect',")

# ================================================================ 3) 事件：进入自定义档 + 槽检查
$o = @'
for ($i = 0; $i -lt $script:ChargerStartPills.Count; $i++) {
    $v = [int]$script:ChargerStartPills[$i].Id
    $n["ChgS$i"].Add_MouseLeftButtonUp({
        $script:MiscSel.Start = $v
'@ -replace "`r`n", "`n"
Must $t $o '事件 ChgS 段头'
$n1 = @'
for ($i = 0; $i -lt $script:ChargerStartPills.Count; $i++) {
    $v = [int]$script:ChargerStartPills[$i].Id
    $n["ChgS$i"].Add_MouseLeftButtonUp({
        # 点上排刻度就直接进"自定义"档（省掉先点「自定义」那一下），并挡掉槽忙时的重复点击
        if (-not (Test-ReqSlotFree)) { $n.StatusText.Text = '上一次写入还没完成，稍等一下再点'; return }
        $script:MiscSel.Charger = 'custom'
        $script:MiscSel.CustomOpen = $true
        $script:MiscSel.Start = $v
'@ -replace "`r`n", "`n"
$t = $t.Replace($o, $n1)

$o = @'
for ($i = 0; $i -lt $script:ChargerStopPills.Count; $i++) {
    $v = [int]$script:ChargerStopPills[$i].Id
    $n["ChgE$i"].Add_MouseLeftButtonUp({
        $script:MiscSel.Stop = $v
'@ -replace "`r`n", "`n"
Must $t $o '事件 ChgE 段头'
$n2 = @'
for ($i = 0; $i -lt $script:ChargerStopPills.Count; $i++) {
    $v = [int]$script:ChargerStopPills[$i].Id
    $n["ChgE$i"].Add_MouseLeftButtonUp({
        if (-not (Test-ReqSlotFree)) { $n.StatusText.Text = '上一次写入还没完成，稍等一下再点'; return }
        $script:MiscSel.Charger = 'custom'
        $script:MiscSel.CustomOpen = $true
        $script:MiscSel.Stop = $v
'@ -replace "`r`n", "`n"
$t = $t.Replace($o, $n2)

Set-Text $ui $t
Write-Host '[1/2] ClevoHelper.ps1  XAML 轨道 + $names + 事件（自动进自定义档、槽忙提示）'

# ================================================================ 4) paint
$t = Get-Text $pt
$o = @'
            $sel.Start = [int]$mi.ChargerStart
            $sel.Stop = [int]$mi.ChargerStop
'@ -replace "`r`n", "`n"
Must $t $o 'paint 669-670'
$t = $t.Replace($o, @'
            # 写入在飞时先显示"我刚点的那个值"，等 EC 回读回来再以硬件为准。
            # 少了这一句，点完刻度会"跳回去再跳过来"，看起来像没点上。
            $pendMisc = ($script:Sync.Pending -and $script:Sync.Pending.Kind -eq 'misc')
            $sel.Start = $(if ($pendMisc) { [int]$script:MiscSel.Start } else { [int]$mi.ChargerStart })
            $sel.Stop = $(if ($pendMisc) { [int]$script:MiscSel.Stop } else { [int]$mi.ChargerStop })
'@ -replace "`r`n", "`n")

$o = @'
        if ($null -ne $mi) {
            $n.ChargerHint.Text = $(if ($mi.ChargerEnabled) { 'EC：{0}% 起 / {1}% 停' -f $mi.ChargerStart, $mi.ChargerStop }
                else { 'EC：不限制（充满 100%）' })
            if ($chgSel -ne 'custom') { $n.ChargerHint.Text += '   ·   点「自定义」可改阈值' }
        }
        # 自定义阈值行：**常驻**，但只有自定义档可选中。不可选时整体变暗 + 不接受点击
        # （和风扇节点行同一套做法：非自定义模式下就是"看得见、点不动"）。
        $editable = ($chgSel -eq 'custom')
        $n.ChgStartLabel.Opacity = $(if ($editable) { 1.0 } else { 0.35 })
        $n.ChgStopLabel.Opacity = $(if ($editable) { 1.0 } else { 0.35 })
        for ($i = 0; $i -lt $script:ChargerStartPills.Count; $i++) {
            $v = [int]$script:ChargerStartPills[$i].Id
            # 可点 = 在自定义档 且 组合合法（起始 < 停止）
            $clickable = $editable -and (($null -eq $mi) -or ($v -lt [int]$sel.Stop))
            Set-Pill $n["ChgS$i"] $n["ChgS${i}T"] ($v -eq [int]$sel.Start) '#FF57B0FF'
            $n["ChgS$i"].Opacity = $(if ($clickable) { 1.0 } else { 0.3 })
            $n["ChgS$i"].IsHitTestVisible = $clickable
        }
        for ($i = 0; $i -lt $script:ChargerStopPills.Count; $i++) {
            $v = [int]$script:ChargerStopPills[$i].Id
            $clickable = $editable -and (($null -eq $mi) -or ($v -gt [int]$sel.Start))
            Set-Pill $n["ChgE$i"] $n["ChgE${i}T"] ($v -eq [int]$sel.Stop) '#FF57B0FF'
            $n["ChgE$i"].Opacity = $(if ($clickable) { 1.0 } else { 0.3 })
            $n["ChgE$i"].IsHitTestVisible = $clickable
        }
'@ -replace "`r`n", "`n"
Must $t $o 'paint 682-705 充电段'

$new = @'
        # ---- 充电窗口：一根轨道 + 上排（开始）/ 下排（停止）刻度 ----
        # 位置即角色：上排只会设开始、下排只会设停止，所以不需要"这一点该改哪一端"的判定；
        # 非法的那一颗（开始 ≥ 停止）照旧置灰不可点 —— 与原来 11 颗药丸同一套规则。
        $editable = ($chgSel -eq 'custom')
        $n.ChgStartLabel.Opacity = $(if ($editable) { 1.0 } else { 0.35 })
        $n.ChgStopLabel.Text = $(if ($null -ne $mi) {
                $(if ($mi.ChargerEnabled) { '{0}% → {1}%' -f [int]$sel.Start, [int]$sel.Stop } else { '不限制（充满 100%）' })
            } else { '--' })
        $n.ChgStopLabel.Opacity = $(if ($editable) { 1.0 } else { 0.6 })

        $hasTicks = ($script:ChargerStartPills.Count + $script:ChargerStopPills.Count) -gt 0
        # 空态：EC 没报可选窗口时整条轨道收起来，不留一条点不动的空条
        $n.ChgTrackBox.Visibility = $(if ($hasTicks) { 'Visible' } else { 'Collapsed' })
        $n.ChgEffect.Visibility = $n.ChgTrackBox.Visibility
        if ($hasTicks -and $null -ne $mi) {
            # 首帧布局没算完时 ActualWidth 还是 0，用内容列宽兜底，下一帧自动纠正
            $w = [double]$n.ChgTrackBox.ActualWidth
            if ($w -le 0) { $w = 396.0 }
            $padx = 12.0                      # 两端各留半个刻度宽，免得贴边被裁
            $inner = [Math]::Max(0.0, $w - $padx * 2)
            $n.ChgTrack.Width = $inner
            [System.Windows.Controls.Canvas]::SetLeft($n.ChgTrack, $padx)
            $sx = $padx + $inner * ([double][int]$sel.Start / 100.0)
            $ex = $padx + $inner * ([double][int]$sel.Stop / 100.0)
            [System.Windows.Controls.Canvas]::SetLeft($n.ChgStartNode, $sx - 4)
            [System.Windows.Controls.Canvas]::SetLeft($n.ChgEndNode, $ex - 4)
            [System.Windows.Controls.Canvas]::SetLeft($n.ChgSpan, $sx)
            $n.ChgSpan.Width = [Math]::Max(0.0, $ex - $sx)
            for ($i = 0; $i -lt $script:ChargerStartPills.Count; $i++) {
                $v = [int]$script:ChargerStartPills[$i].Id
                $x = $padx + $inner * ($v / 100.0)
                [System.Windows.Controls.Canvas]::SetLeft($n["ChgS$i"], $x - 12)
                $clickable = $editable -and ($v -lt [int]$sel.Stop)
                Set-Pill $n["ChgS$i"] $n["ChgS${i}T"] ($v -eq [int]$sel.Start) '#FF57B0FF'
                $n["ChgS$i"].Opacity = $(if ($clickable) { 1.0 } else { 0.3 })
                $n["ChgS$i"].IsHitTestVisible = $clickable
            }
            for ($i = 0; $i -lt $script:ChargerStopPills.Count; $i++) {
                $v = [int]$script:ChargerStopPills[$i].Id
                $x = $padx + $inner * ($v / 100.0)
                [System.Windows.Controls.Canvas]::SetLeft($n["ChgE$i"], $x - 12)
                $clickable = $editable -and ($v -gt [int]$sel.Start)
                Set-Pill $n["ChgE$i"] $n["ChgE${i}T"] ($v -eq [int]$sel.Stop) '#FFB98BFF'
                $n["ChgE$i"].Opacity = $(if ($clickable) { 1.0 } else { 0.3 })
                $n["ChgE$i"].IsHitTestVisible = $clickable
            }
            # 一句话说清"离充满还有多远"：只用已有的充电阈值 + 电池百分比，不新增采样
            $btPct = $(if ($bt -and $bt.Supported) { [int]$bt.Percent } else { -1 })
            $n.ChgEffect.Text = $(if (-not $mi.ChargerEnabled) { '不限制：一直充到 100%' }
                elseif ($btPct -lt 0) { '到 {0}% 停充' -f [int]$sel.Stop }
                elseif ($btPct -ge [int]$sel.Stop) { '已到 {0}%，不再充电' -f [int]$sel.Stop }
                else { '到 {0}% 停充；现在 {1}%，还差 {2} 个百分点' -f [int]$sel.Stop, $btPct, ([int]$sel.Stop - $btPct) })
        }
'@ -replace "`r`n", "`n"
$t = $t.Replace($o, $new)
Set-Text $pt $t
Write-Host '[2/2] panel-paint.ps1  轨道 + 两排刻度绘制 + 一句话说明'

Write-Host ''
Write-Host '--- 语法检查 ---'
foreach ($p in @($ui, $pt)) {
    $errs = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile($p, [ref]$null, [ref]$errs)
    '  {0}: 错误 {1}' -f (Split-Path $p -Leaf), ($errs | Measure-Object).Count
    if ($errs) { $errs | Select-Object -First 3 | ForEach-Object { '     ' + $_.Message } }
}
Write-Host ''
Write-Host '--- 残留（应只剩 ChgS*/ChgE* 的有意使用）---'
'  ChargerHint: ' + (Select-String -Path $ui, $pt -Pattern 'ChargerHint' | Measure-Object).Count
'  ChgStartRow/ChgStopRow: ' + (Select-String -Path $ui, $pt -Pattern 'ChgStartRow|ChgStopRow' | Measure-Object).Count
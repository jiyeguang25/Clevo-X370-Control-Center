# panel-miniwindow.ps1 —— 完整性能监控小窗（v3.0，借鉴 RevoHelper 性能监控小窗 / OpenRevo 迷你抽屉）
#
# 只读复用主面板 $script:Sync.Snapshot，不另开 DCHU 通道；
# 支持 横排 / 竖排、置顶、透明度、仅全屏显示、快速切电源模式。
# 所有设置存 settings.json，默认关。

Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

$script:MiniWin = $null
$script:MiniEls = @{}

function New-MiniWindowXaml {
    return @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="ClevoHelper 性能监控" Width="520" Height="176"
        WindowStyle="None" AllowsTransparency="True" Background="Transparent"
        Topmost="True" ShowInTaskbar="False" FontFamily="Consolas">
  <Border x:Name="MiniRoot" Background="#FF141619" CornerRadius="12" BorderBrush="#FF2B303B" BorderThickness="1" Margin="6">
    <Grid Margin="12,9,12,9">
      <Grid.RowDefinitions>
        <RowDefinition Height="Auto"/>
        <RowDefinition Height="*"/>
        <RowDefinition Height="Auto"/>
        <RowDefinition Height="Auto"/>
      </Grid.RowDefinitions>

      <!-- 标题栏：双行分区（第 1 行标题+关闭，第 2 行操作按钮），窄宽竖排下绝不叠字 -->
      <Grid Grid.Row="0" Margin="0,0,0,6">
        <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
        <Grid Grid.Row="0">
          <StackPanel Orientation="Horizontal" VerticalAlignment="Center">
            <Ellipse Width="8" Height="8" Fill="#FF57B0FF" Margin="0,0,6,0"/>
            <TextBlock Text="ClevoHelper · 性能监控" Foreground="#FFEDF0F5" FontSize="12"
                       FontFamily="Segoe UI" FontWeight="SemiBold"/>
          </StackPanel>
          <TextBlock x:Name="MiniClose" Text="✕" Foreground="#FFC4CDE0" FontSize="12"
                     FontFamily="Segoe UI" HorizontalAlignment="Right" Cursor="Hand" Padding="4,0"/>
        </Grid>
        <StackPanel Grid.Row="1" Orientation="Horizontal" HorizontalAlignment="Right" Margin="0,3,0,0">
          <TextBlock x:Name="MiniLayoutBtn" Text="横排" Foreground="#FFB98BFF" FontSize="11" FontFamily="Segoe UI" Cursor="Hand" Padding="4,1" Margin="0,0,6,0"/>
          <TextBlock x:Name="MiniTopBtn" Text="置顶" Foreground="#FFB98BFF" FontSize="11" FontFamily="Segoe UI" Cursor="Hand" Padding="4,1" Margin="0,0,6,0"/>
          <TextBlock x:Name="MiniFullBtn" Text="仅全屏" Foreground="#FFC4CDE0" FontSize="11" FontFamily="Segoe UI" Cursor="Hand" Padding="4,1" Margin="0,0,6,0"/>
          <TextBlock x:Name="MiniOpacityBtn" Text="100%" Foreground="#FFC4CDE0" FontSize="11" FontFamily="Segoe UI" Cursor="Hand" Padding="4,1"/>
        </StackPanel>
      </Grid>

      <!-- CPU / GPU 指标区：横排时两列，竖排时上下两行 -->
      <Grid x:Name="MiniMetricGrid" Grid.Row="1">
        <Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition/></Grid.ColumnDefinitions>
        <Grid.RowDefinitions><RowDefinition/><RowDefinition Height="0"/></Grid.RowDefinitions>

        <Border x:Name="MiniCpuBox" Grid.Row="0" Grid.Column="0" Background="#FF1E222A" CornerRadius="8" Padding="9,6" Margin="0,0,5,5">
          <StackPanel>
            <TextBlock Text="CPU" Foreground="#FFC4CDE0" FontSize="11" FontFamily="Segoe UI"/>
            <StackPanel Orientation="Horizontal" VerticalAlignment="Center">
              <TextBlock x:Name="MiniCpuTemp" Text="-- °C" Foreground="#FF57B0FF" FontSize="20" FontWeight="Bold"/>
              <TextBlock x:Name="MiniCpuLoad" Text=" --%" Foreground="#FFF2F5FA" FontSize="13" Margin="8,0,0,0"/>
            </StackPanel>
            <TextBlock x:Name="MiniCpuDetail" Text="--MHz · --W · --RPM" Foreground="#FFE2E8F2" FontSize="10.5"/>
            <Border Background="#FF2B303B" CornerRadius="3" Height="4" Margin="0,5,0,0">
              <Border x:Name="MiniCpuBar" Background="#FF57B0FF" CornerRadius="3" Height="4" Width="0" HorizontalAlignment="Left"/>
            </Border>
          </StackPanel>
        </Border>

        <Border x:Name="MiniGpuBox" Grid.Row="0" Grid.Column="1" Background="#FF1E222A" CornerRadius="8" Padding="9,6" Margin="5,0,0,5">
          <StackPanel>
            <TextBlock Text="GPU" Foreground="#FFC4CDE0" FontSize="11" FontFamily="Segoe UI"/>
            <StackPanel Orientation="Horizontal" VerticalAlignment="Center">
              <TextBlock x:Name="MiniGpuTemp" Text="-- °C" Foreground="#FF6FE38A" FontSize="20" FontWeight="Bold"/>
              <TextBlock x:Name="MiniGpuLoad" Text=" --%" Foreground="#FFF2F5FA" FontSize="13" Margin="8,0,0,0"/>
            </StackPanel>
            <TextBlock x:Name="MiniGpuDetail" Text="--MHz · --W · --RPM" Foreground="#FFE2E8F2" FontSize="10.5"/>
            <Border Background="#FF2B303B" CornerRadius="3" Height="4" Margin="0,5,0,0">
              <Border x:Name="MiniGpuBar" Background="#FF6FE38A" CornerRadius="3" Height="4" Width="0" HorizontalAlignment="Left"/>
            </Border>
          </StackPanel>
        </Border>
      </Grid>

      <!-- 内存 / 电源状态：横排单行、竖排双行，窄宽不贴边 -->
      <Grid x:Name="MiniFoot" Grid.Row="2" Margin="0,2,0,6">
        <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
        <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="0"/></Grid.RowDefinitions>
        <StackPanel Grid.Row="0" Grid.Column="0" Orientation="Horizontal" VerticalAlignment="Center">
          <TextBlock x:Name="MiniMem" Text="内存 --%" Foreground="#FFE2E8F2" FontSize="11"/>
          <Border Background="#FF2B303B" CornerRadius="3" Height="4" Width="56" Margin="6,0,0,0" VerticalAlignment="Center">
            <Border x:Name="MiniMemBar" Background="#FFB98BFF" CornerRadius="3" Height="4" Width="0" HorizontalAlignment="Left"/>
          </Border>
        </StackPanel>
        <TextBlock x:Name="MiniMode" Grid.Row="0" Grid.Column="1" Text="电源 -- · 风扇 -- · 电量 --" Foreground="#FFC4CDE0" FontSize="11"
                   HorizontalAlignment="Right" Margin="6,0,0,0" FontFamily="Segoe UI"/>
      </Grid>

      <!-- 快速切电源模式 -->
      <StackPanel Grid.Row="3" Orientation="Horizontal">
        <Border x:Name="MiniPwr0" Background="#FF262A33" CornerRadius="7" Padding="10,3" Margin="0,0,5,0" Cursor="Hand">
          <TextBlock x:Name="MiniPwr0T" Text="省电" Foreground="#FFE2E8F2" FontSize="11" FontFamily="Segoe UI" TextAlignment="Center"/>
        </Border>
        <Border x:Name="MiniPwr1" Background="#FF262A33" CornerRadius="7" Padding="10,3" Margin="0,0,5,0" Cursor="Hand">
          <TextBlock x:Name="MiniPwr1T" Text="安静" Foreground="#FFE2E8F2" FontSize="11" FontFamily="Segoe UI" TextAlignment="Center"/>
        </Border>
        <Border x:Name="MiniPwr2" Background="#FF262A33" CornerRadius="7" Padding="10,3" Margin="0,0,5,0" Cursor="Hand">
          <TextBlock x:Name="MiniPwr2T" Text="均衡" Foreground="#FFE2E8F2" FontSize="11" FontFamily="Segoe UI" TextAlignment="Center"/>
        </Border>
        <Border x:Name="MiniPwr3" Background="#FF262A33" CornerRadius="7" Padding="10,3" Cursor="Hand">
          <TextBlock x:Name="MiniPwr3T" Text="性能" Foreground="#FFE2E8F2" FontSize="11" FontFamily="Segoe UI" TextAlignment="Center"/>
        </Border>
      </StackPanel>
    </Grid>
  </Border>
</Window>
'@
}

function Get-MiniSetting([string]$Key, $Default) {
    if ($script:Settings -and $null -ne $script:Settings[$Key]) { return $script:Settings[$Key] }
    return $Default
}

function Save-MiniSetting([string]$Key, $Value) {
    $script:Settings[$Key] = $Value
    Save-Settings
    Update-MiniWindow
}

function Apply-MiniLayout {
    if (-not $script:MiniEls.MiniMetricGrid) { return }
    $vertical = ((Get-MiniSetting 'MiniLayout' 'row') -eq 'column')
    if ($vertical) {
        $script:MiniEls.MiniMetricGrid.RowDefinitions[1].Height = [System.Windows.GridLength]::Auto
        $script:MiniEls.MiniCpuBox.SetValue([System.Windows.Controls.Grid]::RowProperty, 0)
        $script:MiniEls.MiniCpuBox.SetValue([System.Windows.Controls.Grid]::ColumnProperty, 0)
        $script:MiniEls.MiniGpuBox.SetValue([System.Windows.Controls.Grid]::RowProperty, 1)
        $script:MiniEls.MiniGpuBox.SetValue([System.Windows.Controls.Grid]::ColumnProperty, 0)
        $script:MiniEls.MiniCpuBox.Margin = [System.Windows.Thickness]::new(0, 0, 0, 5)
        $script:MiniEls.MiniGpuBox.Margin = [System.Windows.Thickness]::new(0, 0, 0, 0)
        $script:MiniEls.MiniFoot.RowDefinitions[1].Height = [System.Windows.GridLength]::Auto
        $script:MiniEls.MiniMode.SetValue([System.Windows.Controls.Grid]::RowProperty, 1)
        $script:MiniEls.MiniMode.SetValue([System.Windows.Controls.Grid]::ColumnProperty, 0)
        $script:MiniEls.MiniMode.HorizontalAlignment = [System.Windows.HorizontalAlignment]::Left
        $script:MiniEls.MiniMode.Margin = [System.Windows.Thickness]::new(0, 3, 0, 0)
        $script:MiniWin.Width = 300; $script:MiniWin.Height = 320
        $script:MiniEls.MiniLayoutBtn.Text = '竖排'
    }
    else {
        $script:MiniEls.MiniMetricGrid.RowDefinitions[1].Height = [System.Windows.GridLength]::new(0)
        $script:MiniEls.MiniCpuBox.SetValue([System.Windows.Controls.Grid]::RowProperty, 0)
        $script:MiniEls.MiniCpuBox.SetValue([System.Windows.Controls.Grid]::ColumnProperty, 0)
        $script:MiniEls.MiniGpuBox.SetValue([System.Windows.Controls.Grid]::RowProperty, 0)
        $script:MiniEls.MiniGpuBox.SetValue([System.Windows.Controls.Grid]::ColumnProperty, 1)
        $script:MiniEls.MiniCpuBox.Margin = [System.Windows.Thickness]::new(0, 0, 5, 0)
        $script:MiniEls.MiniGpuBox.Margin = [System.Windows.Thickness]::new(5, 0, 0, 0)
        $script:MiniEls.MiniFoot.RowDefinitions[1].Height = [System.Windows.GridLength]::new(0)
        $script:MiniEls.MiniMode.SetValue([System.Windows.Controls.Grid]::RowProperty, 0)
        $script:MiniEls.MiniMode.SetValue([System.Windows.Controls.Grid]::ColumnProperty, 1)
        $script:MiniEls.MiniMode.HorizontalAlignment = [System.Windows.HorizontalAlignment]::Right
        $script:MiniEls.MiniMode.Margin = [System.Windows.Thickness]::new(6, 0, 0, 0)
        $script:MiniWin.Width = 520; $script:MiniWin.Height = 176
        $script:MiniEls.MiniLayoutBtn.Text = '横排'
    }
}

function Show-MiniWindow {
    if ($script:MiniWin -and $script:MiniWin.IsLoaded) {
        # 仅全屏模式：非全屏时不强行唤出小窗，避免遮挡常规窗口
        if ([bool](Get-MiniSetting 'MiniFullscreenOnly' 0) -and
            (Get-Command Test-ForegroundFullscreen -ErrorAction SilentlyContinue) -and
            -not (Test-ForegroundFullscreen)) { return }
        if (-not [bool](Get-MiniSetting 'MiniFullscreenOnly' 0)) { $script:MiniWin.Activate() }
        return
    }
    try {
        $w = [System.Windows.Markup.XamlReader]::Parse((New-MiniWindowXaml))
        $script:MiniEls = @{}
        $names = @('MiniRoot','MiniLayoutBtn','MiniTopBtn','MiniFullBtn','MiniOpacityBtn','MiniClose',
                   'MiniMetricGrid','MiniCpuBox','MiniGpuBox','MiniFoot','MiniCpuTemp','MiniCpuLoad','MiniCpuDetail',
                   'MiniGpuTemp','MiniGpuLoad','MiniGpuDetail','MiniCpuBar','MiniGpuBar','MiniMem','MiniMemBar','MiniMode',
                   'MiniPwr0','MiniPwr1','MiniPwr2','MiniPwr3','MiniPwr0T','MiniPwr1T','MiniPwr2T','MiniPwr3T')
        foreach ($nm in $names) { $script:MiniEls[$nm] = $w.FindName($nm) }

        $script:MiniEls.MiniClose.Add_MouseLeftButtonUp({
            Save-MiniSetting 'MiniWindow' 0
            Close-MiniWindow
            Update-Panel
        })
        $script:MiniEls.MiniLayoutBtn.Add_MouseLeftButtonUp({
            $next = if ((Get-MiniSetting 'MiniLayout' 'row') -eq 'row') { 'column' } else { 'row' }
            Save-MiniSetting 'MiniLayout' $next
        })
        $script:MiniEls.MiniTopBtn.Add_MouseLeftButtonUp({
            $on = -not [bool](Get-MiniSetting 'MiniTopmost' 1)
            Save-MiniSetting 'MiniTopmost' $(if ($on) { 1 } else { 0 })
        })
        $script:MiniEls.MiniFullBtn.Add_MouseLeftButtonUp({
            $on = -not [bool](Get-MiniSetting 'MiniFullscreenOnly' 0)
            Save-MiniSetting 'MiniFullscreenOnly' $(if ($on) { 1 } else { 0 })
        })
        $script:MiniEls.MiniOpacityBtn.Add_MouseLeftButtonUp({
            $cur = [int](Get-MiniSetting 'MiniOpacity' 100)
            $next = switch ($cur) { 100 { 75 } 75 { 50 } 50 { 30 } default { 100 } }
            Save-MiniSetting 'MiniOpacity' $next
        })
        $pwrs = @(1, 0, 3, 2)
        for ($i = 0; $i -lt 4; $i++) {
            $mode = $pwrs[$i]
            $script:MiniEls["MiniPwr$i"].Add_MouseLeftButtonUp({
                if (Test-ReqSlotFree) { Request-Write -Mode $mode -Kind 'power' }
            }.GetNewClosure())
        }

        $wa = [System.Windows.SystemParameters]::WorkArea
        $w.Left = $wa.Right - $w.Width - 22
        $w.Top  = $wa.Bottom - $w.Height - 22
        $w.Show()
        $script:MiniWin = $w
        $w.Add_Closed({ $script:MiniWin = $null })
        if ([int]$script:Settings.MiniWindow -ne 1) { $script:Settings.MiniWindow = 1; Save-Settings }
        Apply-MiniLayout
        if (Get-Command Apply-Theme -ErrorAction SilentlyContinue) { Apply-Theme $script:Settings.Theme $w.Content }
        Update-MiniWindow
        Write-Dbg 'MINI: 性能监控小窗已打开'
    }
    catch { Write-Dbg ('MINI: 打开失败 ' + $_.Exception.Message); Set-Status ('性能小窗打开失败：' + $_.Exception.Message) '#FFE38A6F' }
}

function Close-MiniWindow {
    try { if ($script:MiniWin) { $script:MiniWin.Close(); $script:MiniWin = $null } } catch { }
}

function Update-MiniWindow {
    if (-not $script:MiniWin -or -not $script:MiniEls.MiniCpuTemp) { return }
    $s = $script:Sync.Snapshot
    if (-not $s) { return }
    try {
        # 仅全屏显示：非全屏时自动隐藏、全屏时恢复（不关闭窗口）
        if ([bool](Get-MiniSetting 'MiniFullscreenOnly' 0) -and (Get-Command Test-ForegroundFullscreen -ErrorAction SilentlyContinue)) {
            $fs = Test-ForegroundFullscreen
            if ($fs -and -not $script:MiniWin.IsVisible) { $script:MiniWin.Show() }
            elseif (-not $fs -and $script:MiniWin.IsVisible) { $script:MiniWin.Hide() }
        }
        elseif (-not $script:MiniWin.IsVisible) { $script:MiniWin.Show() }

        $script:MiniWin.Topmost = [bool](Get-MiniSetting 'MiniTopmost' 1)
        $op = [int](Get-MiniSetting 'MiniOpacity' 100)
        $script:MiniEls.MiniRoot.Opacity = [Math]::Max(0.2, [Math]::Min(1.0, $op / 100.0))
        $script:MiniEls.MiniOpacityBtn.Text = "$op%"
        $script:MiniEls.MiniTopBtn.Text = $(if ($script:MiniWin.Topmost) { '置顶' } else { '不置顶' })
        $script:MiniEls.MiniFullBtn.Text = $(if ([bool](Get-MiniSetting 'MiniFullscreenOnly' 0)) { '仅全屏' } else { '全屏' })

        $script:MiniEls.MiniCpuTemp.Text = if ($null -ne $s.CpuTemp) { '{0} °C' -f $s.CpuTemp } else { '-- °C' }
        $script:MiniEls.MiniGpuTemp.Text = if ($null -ne $s.GpuTemp) { '{0} °C' -f $s.GpuTemp } else { '-- °C' }
        $script:MiniEls.MiniCpuLoad.Text = if ($null -ne $s.CpuUtil) { '{0:N0}%' -f $s.CpuUtil } else { '--%' }
        $script:MiniEls.MiniGpuLoad.Text = if ($null -ne $s.GpuUtil) { '{0:N0}%' -f $s.GpuUtil } else { '--%' }
        $cpuTrack = [Math]::Max(60, [double]$script:MiniEls.MiniCpuBox.ActualWidth - 20)
        $gpuTrack = [Math]::Max(60, [double]$script:MiniEls.MiniGpuBox.ActualWidth - 20)
        $script:MiniEls.MiniCpuBar.Width = [Math]::Round($cpuTrack * [Math]::Max(0,[Math]::Min(100,[double]$s.CpuUtil)) / 100)
        $script:MiniEls.MiniGpuBar.Width = [Math]::Round($gpuTrack * [Math]::Max(0,[Math]::Min(100,[double]$s.GpuUtil)) / 100)
        $script:MiniEls.MiniCpuDetail.Text = '{0}MHz · {1}W · {2}RPM' -f `
            $(if ($null -ne $s.CpuMhz) { '{0:N0}' -f $s.CpuMhz } else { '--' }), `
            $(if ($null -ne $s.CpuWatts) { '{0:N0}' -f $s.CpuWatts } else { '--' }), `
            $(if ($null -ne $s.CpuFanRpm) { '{0:N0}' -f $s.CpuFanRpm } else { '--' })
        $script:MiniEls.MiniGpuDetail.Text = '{0}MHz · {1}W · {2}RPM' -f `
            $(if ($null -ne $s.GpuMhz) { '{0:N0}' -f $s.GpuMhz } else { '--' }), `
            $(if ($null -ne $s.GpuWatts) { '{0:N0}' -f $s.GpuWatts } else { '--' }), `
            $(if ($null -ne $s.GpuFanRpm) { '{0:N0}' -f $s.GpuFanRpm } else { '--' })
        $totMB = [int]$script:Sync.TotalRamMB
        if ($totMB -gt 0 -and $null -ne $s.RamFreeMB) {
            $memUsedPct = [Math]::Round(100.0 * ($totMB - [int]$s.RamFreeMB) / $totMB)
            $script:MiniEls.MiniMem.Text = '内存 {0:N0}% · 已用 {1:N1}/{2:N1} GB' -f $memUsedPct, (($totMB - [int]$s.RamFreeMB) / 1024), ($totMB / 1024)
            $script:MiniEls.MiniMemBar.Width = [Math]::Round(56 * $memUsedPct / 100)
        }
        else { $script:MiniEls.MiniMem.Text = '内存 --%' }
        $pn = if ($script:PowerPills) { ($script:PowerPills | Where-Object Id -eq $s.PowerMode | Select-Object -First 1).Label } else { $null }
        $fn = if ($script:FanPills) { ($script:FanPills | Where-Object { $_.Mode -eq $s.FanMode } | Select-Object -First 1).Label } else { $null }
        $bt = if ($s.Misc -and $s.Misc.Battery -and $s.Misc.Battery.Supported) { $s.Misc.Battery } else { $null }
        $bat = if ($bt) { '{0:N0}%' -f [int]$bt.Percent } else { '--' }
        $script:MiniEls.MiniMode.Text = '电源 {0} · 风扇 {1} · 电量 {2}' -f $(if ($pn) { $pn } else { '--' }), $(if ($fn) { $fn } else { '--' }), $bat
        $pwrs = @(1, 0, 3, 2)
        for ($i = 0; $i -lt 4; $i++) {
            $on = ($s.PowerMode -eq $pwrs[$i])
            $script:MiniEls["MiniPwr$i"].Background = Get-Brush $(if ($on) { '#FFD6A23C' } else { '#FF262A33' })
            $script:MiniEls["MiniPwr${i}T"].Foreground = Get-Brush $(if ($on) { '#FFFFFFFF' } else { '#FFE2E8F2' })
        }
    }
    catch { Write-Dbg ('MINI: 刷新失败 ' + $_.Exception.Message) }
}

function Set-MiniWindow([bool]$On) {
    $script:Settings.MiniWindow = if ($On) { 1 } else { 0 }
    Save-Settings
    if ($On) { Show-MiniWindow } else { Close-MiniWindow }
    Set-Status ('性能监控小窗 → ' + $(if ($On) { '开（可切横/竖排、置顶、透明度、仅全屏）' } else { '关' }) + '；可在托盘/系统页随时开关')
    Write-Dbg ('MINI: 开关 → ' + $On)
}

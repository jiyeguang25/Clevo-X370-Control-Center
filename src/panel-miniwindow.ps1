# panel-miniwindow.ps1 —— 置顶性能监控小窗（借鉴 RevoHelper 的监控小窗 / OpenRevo 迷你抽屉）
#
# 由 ClevoHelper.ps1 dot-source 载入。只读采样复用主面板的 $script:Sync.Snapshot，
# 不另开 DCHU 通道；快捷模式按钮走主面板同一个 Request-Write 请求槽，带读回校验。
# 开关状态存在 settings.json 的 MiniWindow（默认关，不替用户打开）。

Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

$script:MiniWin = $null
$script:MiniEls = @{}

function New-MiniWindowXaml {
    return @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="ClevoHelper 性能小窗" Width="268" Height="188"
        WindowStyle="None" AllowsTransparency="True" Background="Transparent"
        Topmost="True" ShowInTaskbar="False" FontFamily="Consolas">
  <Border Background="#FF141619" CornerRadius="12" BorderBrush="#FF3B4252" BorderThickness="1" Margin="6">
    <Grid Margin="12,10,12,10">
      <Grid.RowDefinitions>
        <RowDefinition Height="Auto"/>
        <RowDefinition Height="*"/>
        <RowDefinition Height="Auto"/>
      </Grid.RowDefinitions>
      <StackPanel Grid.Row="0" Orientation="Horizontal" VerticalAlignment="Center" Margin="0,0,0,6">
        <Ellipse Width="8" Height="8" Fill="#FF57B0FF" Margin="0,0,6,0"/>
        <TextBlock Text="ClevoHelper · 速览" Foreground="#FFEDF0F5" FontSize="11" FontFamily="Segoe UI" FontWeight="SemiBold"/>
        <TextBlock x:Name="MiniClose" Text="  ✕" Foreground="#FF8A93A6" FontSize="11" HorizontalAlignment="Right"
                   Margin="108,0,0,0" Cursor="Hand"/>
      </StackPanel>
      <Grid Grid.Row="1">
        <Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition/></Grid.ColumnDefinitions>
        <Border Grid.Column="0" Background="#FF1E222A" CornerRadius="8" Padding="8,6" Margin="0,0,5,0">
          <StackPanel>
            <TextBlock Text="CPU" Foreground="#FF8A93A6" FontSize="10" FontFamily="Segoe UI"/>
            <TextBlock x:Name="MiniCpuTemp" Text="-- °C" Foreground="#FF57B0FF" FontSize="20" FontWeight="Bold"/>
            <TextBlock x:Name="MiniCpuFan" Text="-- RPM" Foreground="#FF98A1B3" FontSize="10"/>
          </StackPanel>
        </Border>
        <Border Grid.Column="1" Background="#FF1E222A" CornerRadius="8" Padding="8,6" Margin="5,0,0,0">
          <StackPanel>
            <TextBlock Text="GPU" Foreground="#FF8A93A6" FontSize="10" FontFamily="Segoe UI"/>
            <TextBlock x:Name="MiniGpuTemp" Text="-- °C" Foreground="#FF57B0FF" FontSize="20" FontWeight="Bold"/>
            <TextBlock x:Name="MiniGpuFan" Text="-- RPM" Foreground="#FF98A1B3" FontSize="10"/>
          </StackPanel>
        </Border>
      </Grid>
      <StackPanel Grid.Row="2" Margin="0,8,0,0">
        <TextBlock x:Name="MiniMode" Text="电源 -- · 风扇 --" Foreground="#FF8A93A6" FontSize="10" FontFamily="Segoe UI" Margin="0,0,0,5"/>
        <StackPanel Orientation="Horizontal">
          <Border x:Name="MiniPwr0" Background="#FF262A33" CornerRadius="7" Padding="8,3" Margin="0,0,4,0" Cursor="Hand">
            <TextBlock x:Name="MiniPwr0T" Text="省电" Foreground="#FF98A1B3" FontSize="10" FontFamily="Segoe UI" TextAlignment="Center"/>
          </Border>
          <Border x:Name="MiniPwr1" Background="#FF262A33" CornerRadius="7" Padding="8,3" Margin="0,0,4,0" Cursor="Hand">
            <TextBlock x:Name="MiniPwr1T" Text="安静" Foreground="#FF98A1B3" FontSize="10" FontFamily="Segoe UI" TextAlignment="Center"/>
          </Border>
          <Border x:Name="MiniPwr2" Background="#FF262A33" CornerRadius="7" Padding="8,3" Margin="0,0,4,0" Cursor="Hand">
            <TextBlock x:Name="MiniPwr2T" Text="均衡" Foreground="#FF98A1B3" FontSize="10" FontFamily="Segoe UI" TextAlignment="Center"/>
          </Border>
          <Border x:Name="MiniPwr3" Background="#FF262A33" CornerRadius="7" Padding="8,3" Cursor="Hand">
            <TextBlock x:Name="MiniPwr3T" Text="性能" Foreground="#FF98A1B3" FontSize="10" FontFamily="Segoe UI" TextAlignment="Center"/>
          </Border>
        </StackPanel>
      </StackPanel>
    </Grid>
  </Border>
</Window>
'@
}

function Show-MiniWindow {
    if ($script:MiniWin -and $script:MiniWin.IsLoaded) { $script:MiniWin.Activate(); return }
    try {
        $w = [System.Windows.Markup.XamlReader]::Parse((New-MiniWindowXaml))
        $script:MiniEls = @{}
        foreach ($nm in 'MiniCpuTemp','MiniGpuTemp','MiniCpuFan','MiniGpuFan','MiniMode','MiniClose','MiniPwr0','MiniPwr1','MiniPwr2','MiniPwr3','MiniPwr0T','MiniPwr1T','MiniPwr2T','MiniPwr3T') {
            $script:MiniEls[$nm] = $w.FindName($nm)
        }
        $script:MiniEls.MiniClose.Add_MouseLeftButtonUp({
            $script:Settings.MiniWindow = 0
            Save-Settings
            Close-MiniWindow
            Update-Panel
        })
        $pwrs = @(1, 0, 3, 2)   # 与散热页电源模式按钮顺序一致（省电/安静/均衡/性能）
        for ($i = 0; $i -lt 4; $i++) {
            $mode = $pwrs[$i]
            $script:MiniEls["MiniPwr$i"].Add_MouseLeftButtonUp({
                if (Test-ReqSlotFree) { Request-Write -Mode $mode -Kind 'power' }
            }.GetNewClosure())
        }
        # 右下角放置，不遮挡主窗口（借鉴 OpenRevo 迷你抽屉的随手可达）
        $wa = [System.Windows.SystemParameters]::WorkArea
        $w.Left = $wa.Right - 290
        $w.Top  = $wa.Bottom - 230
        $w.Show()
        $script:MiniWin = $w
        $w.Add_Closed({ $script:MiniWin = $null })
        Update-MiniWindow
        Write-Dbg 'MINI: 性能小窗已打开'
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
        $script:MiniEls.MiniCpuTemp.Text = if ($null -ne $s.CpuTemp) { '{0} °C' -f $s.CpuTemp } else { '-- °C' }
        $script:MiniEls.MiniGpuTemp.Text = if ($null -ne $s.GpuTemp) { '{0} °C' -f $s.GpuTemp } else { '-- °C' }
        $script:MiniEls.MiniCpuFan.Text  = if ($null -ne $s.CpuFanRpm) { '{0:N0} RPM' -f $s.CpuFanRpm } else { '-- RPM' }
        $script:MiniEls.MiniGpuFan.Text  = if ($null -ne $s.GpuFanRpm) { '{0:N0} RPM' -f $s.GpuFanRpm } else { '-- RPM' }
        $pn = if ($script:PowerPills) { ($script:PowerPills | Where-Object Id -eq $s.PowerMode | Select-Object -First 1).Label } else { $null }
        $fn = if ($script:FanPills) { ($script:FanPills | Where-Object { $_.Mode -eq $s.FanMode } | Select-Object -First 1).Label } else { $null }
        $script:MiniEls.MiniMode.Text = '电源 {0} · 风扇 {1}' -f $(if ($pn) { $pn } else { '--' }), $(if ($fn) { $fn } else { '--' })
        $pwrs = @(1, 0, 3, 2)
        for ($i = 0; $i -lt 4; $i++) {
            $on = ($s.PowerMode -eq $pwrs[$i])
            $script:MiniEls["MiniPwr$i"].Background = Get-Brush $(if ($on) { '#FF7C5CFF' } else { '#FF262A33' })
            $script:MiniEls["MiniPwr${i}T"].Foreground = Get-Brush $(if ($on) { '#FFFFFFFF' } else { '#FF98A1B3' })
        }
    }
    catch { Write-Dbg ('MINI: 刷新失败 ' + $_.Exception.Message) }
}

function Set-MiniWindow([bool]$On) {
    $script:Settings.MiniWindow = if ($On) { 1 } else { 0 }
    Save-Settings
    if ($On) { Show-MiniWindow } else { Close-MiniWindow }
    Set-Status ('性能监控小窗 → ' + $(if ($On) { '开（置顶，右下角）' } else { '关' }) + '；可在托盘/系统页随时开关')
    Write-Dbg ('MINI: 开关 → ' + $On)
}

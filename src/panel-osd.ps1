# panel-osd.ps1 —— v3.0 原生游戏 OSD 浮窗（借鉴 OpenRevo 单二进制原生浮层思路）
#
# 由 ClevoHelper.ps1 dot-source 载入，共享 $script: 作用域；不碰 $n 里的任何现有控件，
# 也不直接调用任何 DCHU/HID 写入函数。所有需要写硬件的动作一律由调用方走
# Request-Write -Mode <int> -Kind 'power' 塞进 $script:Sync.Pending 请求槽。
#
# 设计要点：
#   * 一个复用的 WPF 无边框置顶浮窗（$script:OsdWin），Show-Osd 每次只改文字、复位计时器；
#   * ShowActivated=$false + WS_EX_NOACTIVATE + WS_EX_TRANSPARENT + WS_EX_TOOLWINDOW：
#     不抢焦点、鼠标点击穿透到后面的游戏、不进 Alt-Tab；
#   * 淡入淡出用 WPF Opacity 动画，DispatcherTimer 计时自动关闭；
#   * 设置键：OsdEnabled(1) / OsdDuration(2) / OsdPos('top'|'bottom-right')。
#     本文件只补默认值，不主动写盘；由主代理在设置界面或 Set-Osd 里调用 Save-Settings。

Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

if (-not ('ClevoHelper.V3.OsdNative' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

namespace ClevoHelper.V3 {
    public static class OsdNative {
        public const int GWL_EXSTYLE = -20;
        public const uint WS_EX_TRANSPARENT = 0x00000020;
        public const uint WS_EX_NOACTIVATE  = 0x08000000;
        public const uint WS_EX_TOOLWINDOW  = 0x00000080;

        [DllImport("user32.dll", EntryPoint = "SetWindowLongPtr", SetLastError = true)]
        static extern IntPtr SetWindowLongPtr64(IntPtr hWnd, int nIndex, IntPtr dwNewLong);
        [DllImport("user32.dll", EntryPoint = "SetWindowLong", SetLastError = true)]
        static extern int SetWindowLong32(IntPtr hWnd, int nIndex, int dwNewLong);
        [DllImport("user32.dll", EntryPoint = "GetWindowLongPtr", SetLastError = true)]
        static extern IntPtr GetWindowLongPtr64(IntPtr hWnd, int nIndex);
        [DllImport("user32.dll", EntryPoint = "GetWindowLong", SetLastError = true)]
        static extern int GetWindowLong32(IntPtr hWnd, int nIndex);

        public static IntPtr GetExStyle(IntPtr hWnd) {
            return IntPtr.Size == 8
                ? GetWindowLongPtr64(hWnd, GWL_EXSTYLE)
                : new IntPtr(GetWindowLong32(hWnd, GWL_EXSTYLE));
        }
        public static IntPtr SetExStyle(IntPtr hWnd, IntPtr value) {
            return IntPtr.Size == 8
                ? SetWindowLongPtr64(hWnd, GWL_EXSTYLE, value)
                : new IntPtr(SetWindowLong32(hWnd, GWL_EXSTYLE, value.ToInt32()));
        }
        /// 点击穿透 + 不激活 + 不进 Alt-Tab；保留原有其它扩展样式位。
        public static void ApplyOverlayStyle(IntPtr hWnd) {
            if (hWnd == IntPtr.Zero) return;
            IntPtr cur = GetExStyle(hWnd);
            long val = cur.ToInt64() | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            SetExStyle(hWnd, new IntPtr(val));
        }
        public static uint GetOverlayStyleBits(IntPtr hWnd) {
            return (uint)(GetExStyle(hWnd).ToInt64() & (WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW));
        }
    }
}
'@
}

# OSD 运行时状态（只放本模块自己的引用，避免和主面板的 $script:Win / $n 冲突）
$script:OsdWin = $null
$script:OsdEls = @{}
$script:OsdTimer = $null
$script:OsdVisible = $false
$script:OsdFadeInMs = 140
$script:OsdFadeOutMs = 260

function Initialize-OsdSettings {
    if (-not $script:Settings) { $script:Settings = @{} }
    if ($null -eq $script:Settings.OsdEnabled) { $script:Settings.OsdEnabled = 1 }
    if ($null -eq $script:Settings.OsdDuration) { $script:Settings.OsdDuration = 2 }
    if (-not $script:Settings.OsdPos) { $script:Settings.OsdPos = 'top' }
    elseif ($script:Settings.OsdPos -notin @('top', 'bottom-right')) { $script:Settings.OsdPos = 'top' }
}
Initialize-OsdSettings

function Get-OsdSetting([string]$Name, $Default) {
    if ($script:Settings -and $null -ne $script:Settings.$Name) { return $script:Settings.$Name }
    return $Default
}

# 取主面板的 UI Dispatcher（没有主面板时用当前线程）
function Get-OsdDispatcher {
    try {
        if ($script:Win -and $script:Win.Dispatcher) { return $script:Win.Dispatcher }
    }
    catch { }
    try { return [System.Windows.Threading.Dispatcher]::CurrentDispatcher } catch { return $null }
}

function Get-OsdXaml {
    return @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="ClevoHelper OSD" MinWidth="300" MaxWidth="520"
        SizeToContent="WidthAndHeight" MaxHeight="240"
        WindowStyle="None" AllowsTransparency="True" Background="Transparent"
        Topmost="True" ShowInTaskbar="False" ShowActivated="False"
        Focusable="False" IsHitTestVisible="False">
  <Border Background="#FF141619" BorderBrush="#FF2B303B" BorderThickness="1" CornerRadius="12" Padding="18,12">
    <Grid>
      <Grid.RowDefinitions>
        <RowDefinition Height="Auto"/>
        <RowDefinition Height="Auto"/>
        <RowDefinition Height="Auto"/>
      </Grid.RowDefinitions>
      <StackPanel Grid.Row="0" Orientation="Horizontal" Margin="0,0,0,4">
        <Border Width="3" Height="12" Background="#FFB98BFF" CornerRadius="1" Margin="0,0,7,0" VerticalAlignment="Center"/>
        <TextBlock x:Name="OsdTitle" Text="" Foreground="#FF98A1B3" FontSize="11"
                   FontFamily="Segoe UI" VerticalAlignment="Center" TextWrapping="Wrap"/>
      </StackPanel>
      <TextBlock x:Name="OsdValue" Grid.Row="1" Text="" Foreground="#FFB98BFF"
                 FontFamily="Segoe UI" FontSize="18" FontWeight="SemiBold"
                 TextWrapping="Wrap" TextAlignment="Left" LineHeight="24"/>
      <TextBlock x:Name="OsdSub" Grid.Row="2" Text="" Foreground="#FF8A93A6"
                 FontFamily="Segoe UI" FontSize="11" Margin="0,4,0,0"
                 TextWrapping="Wrap" LineHeight="16"/>
    </Grid>
  </Border>
</Window>
'@
}

function Set-OsdPosition($w) {
    try {
        $wa = [System.Windows.SystemParameters]::WorkArea
        $pos = [string](Get-OsdSetting 'OsdPos' 'top')
        if ($pos -eq 'bottom-right') {
            $w.Left = $wa.Right - $w.Width - 24
            $w.Top  = $wa.Bottom - $w.Height - 32
        }
        else {
            $w.Left = $wa.Left + ($wa.Width - $w.Width) / 2
            $w.Top  = $wa.Top + 110
        }
    }
    catch { Write-Dbg ('OSD: 定位失败 ' + $_.Exception.Message) }
}

function Stop-OsdAnimation($w) {
    try { $w.BeginAnimation([System.Windows.Window]::OpacityProperty, $null) } catch { }
}

function New-OsdWindow {
    if ($script:OsdWin) { return $script:OsdWin }
    $w = [System.Windows.Markup.XamlReader]::Parse((Get-OsdXaml))
    $script:OsdEls = @{
        OsdTitle = $w.FindName('OsdTitle')
        OsdValue = $w.FindName('OsdValue')
        OsdSub   = $w.FindName('OsdSub')
    }
    $w.Add_SourceInitialized({
        try {
            $hwnd = (New-Object System.Windows.Interop.WindowInteropHelper($w)).Handle
            [ClevoHelper.V3.OsdNative]::ApplyOverlayStyle($hwnd)
            Write-Dbg ('OSD: overlay style bits=0x{0:X}' -f [ClevoHelper.V3.OsdNative]::GetOverlayStyleBits($hwnd))
        }
        catch { Write-Dbg ('OSD: 设置扩展样式失败 ' + $_.Exception.Message) }
    }.GetNewClosure())
    $w.Add_Closed({
        $script:OsdVisible = $false
        $script:OsdWin = $null
        $script:OsdEls = @{}
    }.GetNewClosure())
    Set-OsdPosition $w
    $t = New-Object System.Windows.Threading.DispatcherTimer
    $t.Interval = [TimeSpan]::FromSeconds([double](Get-OsdSetting 'OsdDuration' 2))
    $t.Add_Tick({
        $t.Stop()
        Hide-Osd -Fade $true
    }.GetNewClosure())
    $script:OsdTimer = $t
    $script:OsdWin = $w
    return $w
}

# 淡入：把基值设为 1，动画 0->1 且 FillBehavior=Stop；结束时自然回到基值 1，
# 不依赖 Completed 回调，避免动画结束后透明度回落成 0。
function Start-OsdFadeIn($w) {
    Stop-OsdAnimation $w
    $w.Opacity = 1.0
    $a = New-Object System.Windows.Media.Animation.DoubleAnimation
    $a.From = 0.0
    $a.To = 1.0
    $a.Duration = [TimeSpan]::FromMilliseconds($script:OsdFadeInMs)
    $a.FillBehavior = [System.Windows.Media.Animation.FillBehavior]::Stop
    $w.BeginAnimation([System.Windows.Window]::OpacityProperty, $a)
}

# 淡出：基值先置 0，动画 current->0，Completed 里收起窗口
function Start-OsdFadeOut($w) {
    Stop-OsdAnimation $w
    $start = [double]$w.Opacity
    if ($start -le 0.01) { $start = 1.0 }
    $w.Opacity = 0.0
    $a = New-Object System.Windows.Media.Animation.DoubleAnimation
    $a.From = $start
    $a.To = 0.0
    $a.Duration = [TimeSpan]::FromMilliseconds($script:OsdFadeOutMs)
    $a.FillBehavior = [System.Windows.Media.Animation.FillBehavior]::Stop
    $handler = [System.EventHandler]({
        param($s, $e)
        try {
            $cur = $script:OsdWin
            if ($cur) {
                try { $cur.BeginAnimation([System.Windows.Window]::OpacityProperty, $null) } catch { }
                $cur.Opacity = 0.0
                $cur.Hide()
            }
        }
        catch { }
        $script:OsdVisible = $false
        Write-Dbg 'OSD: 淡出结束并关闭'
    })
    $a.Add_Completed($handler)
    $w.BeginAnimation([System.Windows.Window]::OpacityProperty, $a)
}

# 隐藏 OSD（可在淡出前等待 DurationSec 计时；Fade=$false 时立刻收起）
function Hide-Osd([switch]$Fade) {
    $w = $script:OsdWin
    if (-not $w) { $script:OsdVisible = $false; return }
    try { if ($script:OsdTimer) { $script:OsdTimer.Stop() } } catch { }
    if (-not $Fade) {
        Stop-OsdAnimation $w
        $w.Opacity = 0
        try { $w.Hide() } catch { }
        $script:OsdVisible = $false
        Write-Dbg 'OSD: 关闭（无动画）'
        return
    }
    try {
        if (-not $w.IsVisible) { $script:OsdVisible = $false; return }
        Start-OsdFadeOut $w
    }
    catch {
        Write-Dbg ('OSD: 淡出失败 ' + $_.Exception.Message)
        try { $w.Hide() } catch { }
        $script:OsdVisible = $false
    }
}

# 主入口：显示标题 + 大号值 + 副标题，多次调用复用同一窗口并重置计时器
function Show-Osd {
    [CmdletBinding()]
    param(
        [string]$Title = 'ClevoHelper',
        [Parameter(Mandatory = $true)][string]$Value,
        [string]$Sub = '',
        [double]$DurationSec = 0
    )
    Initialize-OsdSettings
    if ([int](Get-OsdSetting 'OsdEnabled' 1) -eq 0) { return $false }
    $dur = $DurationSec
    if ($dur -le 0) { $dur = [double](Get-OsdSetting 'OsdDuration' 2) }
    if ($dur -lt 0.3) { $dur = 0.3 }
    if ($dur -gt 15) { $dur = 15 }

    # 跨线程调用时编组到 UI Dispatcher，避免 WPF 对象跨线程异常
    $disp = Get-OsdDispatcher
    if ($disp -and -not $disp.CheckAccess()) {
        try {
            $disp.BeginInvoke([System.Action]{ Show-Osd -Title $Title -Value $Value -Sub $Sub -DurationSec $dur }.GetNewClosure())
            return $true
        }
        catch { Write-Dbg ('OSD: 编组失败 ' + $_.Exception.Message); return $false }
    }

    try {
        $w = New-OsdWindow
        $script:OsdEls.OsdTitle.Text = $Title
        $script:OsdEls.OsdValue.Text = $Value
        $script:OsdEls.OsdSub.Text = $Sub
        Set-OsdPosition $w
        if (-not $w.IsVisible) {
            Stop-OsdAnimation $w
            $w.Opacity = 0
            $w.Show()   # ShowActivated=$false：不抢游戏焦点
        }
        $script:OsdTimer.Stop()
        $script:OsdTimer.Interval = [TimeSpan]::FromSeconds($dur)
        $script:OsdTimer.Start()
        $script:OsdVisible = $true
        Start-OsdFadeIn $w
        Write-Dbg ('OSD: 显示 {0} = {1}（{2}s）' -f $Title, $Value, $dur)
        return $true
    }
    catch {
        Write-Dbg ('OSD: 显示失败 ' + $_.Exception.Message)
        return $false
    }
}

# 供自检/测试查询 OSD 是否处于可见状态
function Test-OsdVisible {
    $w = $script:OsdWin
    if (-not $w) { return $false }
    try { return [bool]($script:OsdVisible -and $w.IsLoaded -and $w.IsVisible) }
    catch { return $false }
}

# 供诊断读取当前 OSD 状态（窗口引用、文字、透明样式位）
function Get-OsdState {
    $w = $script:OsdWin
    $bits = 0
    if ($w -and $w.IsLoaded) {
        try {
            $hwnd = (New-Object System.Windows.Interop.WindowInteropHelper($w)).Handle
            $bits = [ClevoHelper.V3.OsdNative]::GetOverlayStyleBits($hwnd)
        }
        catch { }
    }
    return [pscustomobject]@{
        Visible = (Test-OsdVisible)
        HasWindow = ($null -ne $w)
        Title = $(if ($script:OsdEls.OsdTitle) { $script:OsdEls.OsdTitle.Text } else { '' })
        Value = $(if ($script:OsdEls.OsdValue) { $script:OsdEls.OsdValue.Text } else { '' })
        Sub   = $(if ($script:OsdEls.OsdSub)   { $script:OsdEls.OsdSub.Text } else { '' })
        Opacity = $(if ($w) { [double]$w.Opacity } else { 0.0 })
        StyleBits = $bits
        Pos = [string](Get-OsdSetting 'OsdPos' 'top')
    }
}

# 配置 OSD 开关/时长/位置（调用方负责 Settings 的持久化时机）
function Set-Osd {
    [CmdletBinding()]
    param(
        [switch]$On,
        [switch]$Off,
        [double]$DurationSec = -1,
        [string]$Pos = ''
    )
    Initialize-OsdSettings
    if ($On) { $script:Settings.OsdEnabled = 1 }
    if ($Off) { $script:Settings.OsdEnabled = 0 }
    if ($DurationSec -gt 0) { $script:Settings.OsdDuration = [int]$DurationSec }
    if ($Pos) {
        if ($Pos -in @('top', 'bottom-right')) { $script:Settings.OsdPos = $Pos }
        else { Write-Dbg ('OSD: 无效位置 ' + $Pos) }
    }
    if ($script:OsdWin) { Set-OsdPosition $script:OsdWin }
    if ([int]$script:Settings.OsdEnabled -eq 0) { Hide-Osd }
    return $script:Settings
}

# 进程/窗口退出时调用，释放定时器并关闭浮窗
function Close-Osd {
    if ($script:OsdTimer) {
        try { $script:OsdTimer.Stop() } catch { }
        $script:OsdTimer = $null
    }
    $w = $script:OsdWin
    if ($w) {
        try {
            Stop-OsdAnimation $w
            $w.Close()
        }
        catch { Write-Dbg ('OSD: 关闭异常 ' + $_.Exception.Message) }
    }
    $script:OsdWin = $null
    $script:OsdEls = @{}
    $script:OsdVisible = $false
}

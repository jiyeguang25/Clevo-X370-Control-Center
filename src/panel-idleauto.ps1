# panel-idleauto.ps1 —— 空闲自动切省电（借鉴 RevoHelper「空闲时切到办公模式」）
#
# 触发条件：键鼠静默 5 分钟 + CPU/GPU 负载均 < 15% + 前台不是全屏窗口。
# 动作：通过主面板同一个 Request-Write 请求槽切到「省电」（DCHU mode 1），写后照常读回校验。
# 用户回来后**不自动切回**（与 RevoHelper 一致，避免和用户手动选择打架）。
# 状态存 settings.json 的 IdleAuto（默认关，不替用户打开）。

if (-not ('ClevoHelper.IdleWin32' -as [type])) {
    Add-Type -Namespace ClevoHelper -Name IdleWin32 -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)]
public struct LASTINPUTINFO { public uint cbSize; public uint dwTime; }
[DllImport("user32.dll", SetLastError = true)]
public static extern bool GetLastInputInfo(ref LASTINPUTINFO plii);
[DllImport("user32.dll")]
public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")]
public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
[StructLayout(LayoutKind.Sequential)]
public struct RECT { public int Left, Top, Right, Bottom; }
'@
}

$script:IdleAutoSwitched = $false
$script:IdleLastCheck = [datetime]::MinValue

function Get-IdleSeconds {
    $lii = New-Object ClevoHelper.IdleWin32+LASTINPUTINFO
    $lii.cbSize = [uint32][System.Runtime.InteropServices.Marshal]::SizeOf($lii)
    if (-not [ClevoHelper.IdleWin32]::GetLastInputInfo([ref]$lii)) { return -1 }
    # GetTickCount 会回绕（49.7 天），无符号减法可正确处理
    $ticks = [uint32][Environment]::TickCount
    return [int](($ticks - $lii.dwTime) / 1000)
}

function Test-ForegroundFullscreen {
    $h = [ClevoHelper.IdleWin32]::GetForegroundWindow()
    if ($h -eq [IntPtr]::Zero) { return $false }
    $r = New-Object ClevoHelper.IdleWin32+RECT
    if (-not [ClevoHelper.IdleWin32]::GetWindowRect($h, [ref]$r)) { return $false }
    # 用整块屏幕尺寸（含任务栏）而不是工作区：普通"最大化"窗口只覆盖工作区，
    # 只有真全屏（游戏/视频）才会盖住任务栏，这样不会误判最大化窗口为全屏。
    $sw = [System.Windows.SystemParameters]::VirtualScreenWidth
    $sh = [System.Windows.SystemParameters]::VirtualScreenHeight
    return (($r.Right - $r.Left) -ge $sw -and ($r.Bottom - $r.Top) -ge $sh)
}

function Set-IdleAuto([bool]$On) {
    $script:Settings.IdleAuto = if ($On) { 1 } else { 0 }
    Save-Settings
    $script:IdleAutoSwitched = $false
    Set-Status ('空闲自动省电 → ' + $(if ($On) { '开（静默 5 分钟且低负载时切省电，回来不自动切回）' } else { '关' }))
    Write-Dbg ('IDLEAUTO: 开关 → ' + $On)
}

function Invoke-IdleAutoCheck($s) {
    if (-not $script:Settings.IdleAuto -or -not $s -or $null -eq $s.PowerMode) { return }
    # 每 3 秒查一次即可，GetLastInputInfo/GetWindowRect 很轻但没必要每 400ms 跑
    $now = Get-Date
    if (($now - $script:IdleLastCheck).TotalSeconds -lt 3) { return }
    $script:IdleLastCheck = $now

    $idle = Get-IdleSeconds
    if ($idle -lt 0) { return }
    if ($idle -lt 10) {
        # 用户回来了：只复位"本次已触发"标记，不把电源模式改回去
        if ($script:IdleAutoSwitched) { $script:IdleAutoSwitched = $false }
        return
    }
    if ($script:IdleAutoSwitched -or $idle -lt 300) { return }
    if ([int]$s.PowerMode -eq 1) { return }
    if ($null -ne $s.CpuUtil -and [double]$s.CpuUtil -ge 15) { return }
    if ($null -ne $s.GpuUtil -and [double]$s.GpuUtil -ge 15) { return }
    if (Test-ForegroundFullscreen) { return }
    if (-not (Test-ReqSlotFree)) { return }

    $script:IdleAutoSwitched = $true
    Write-Dbg ('IDLEAUTO: 键鼠静默 {0}s，CPU={1}% GPU={2}%，自动切省电' -f $idle, $s.CpuUtil, $s.GpuUtil)
    Request-Write -Mode 1 -Kind 'power'
    Set-Status '空闲 5 分钟且低负载：已自动切省电（回来后不会自动切回）'
}

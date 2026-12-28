# panel-boost.ps1 —— 一键强冷（借鉴 RevoHelper「其它 → 强冷」）
#
# 由 ClevoHelper.ps1 用 dot-source 载入，和其它 panel-*.ps1 共享 $script: 作用域。
# 约定：
#   * 唯一写硬件入口是 Request-Write -Mode <int> -Kind 'fan'|'power'|'restore'，
#     写之前先看 Test-ReqSlotFree；**绝不直接调 DCHU 写函数**；
#   * 状态栏 Set-Status、日志 Write-Dbg、设置 $script:Settings + Save-Settings；
#   * Show-Osd 目前主程序尚未提供，因此用 Invoke-V3Osd 做「若可用则调用」的探测与适配。
#
# 强冷 = FanMode 1 (Max)。看门狗：开启后若 BoostWatchdogSec 秒内 EC 快照未确认
# FanMode=1，则强制 Request-Write -Mode 0 -Kind 'fan' 交回 EC 自动 (Auto)，防止卡死。
# 退出面板时 Stop-Boost 恢复开启前保存的风扇模式。

if ($null -eq $script:Settings) { $script:Settings = @{} }
if ($null -eq $script:Settings.BoostWatchdogSec) { $script:Settings.BoostWatchdogSec = 15 }

$script:Boost = @{
    Active       = $false
    SavedFanMode = $null      # 开启强冷前的 FanMode（0=Auto/1=Max/.../6=Custom）
    Requested    = $false     # 全局快捷键置位：由 Invoke-BoostTick 消费并切换
    PendingMode  = $null      # 请求槽忙时待补发的 fan mode
    StartedAt    = $null      # 看门狗计时起点
    AckAt        = $null      # EC 快照确认 FanMode=1 的时刻
}

function Get-BoostWatchdogSec {
    $sec = 15
    try {
        $v = $script:Settings.BoostWatchdogSec
        if ($null -ne $v) { $sec = [int]$v }
    }
    catch { $sec = 15 }
    return [Math]::Max(3, [Math]::Min(600, $sec))
}

# 自适应调用 Show-Osd：主程序以后加 OSD 时不管参数是 (-Title,-Value)、
# (-Title,-Text)、(-Text) 还是 (-Message)，这里都能接上；没有就不打扰。
function Invoke-V3Osd([string]$Title, [string]$Text = '') {
    $cmd = Get-Command Show-Osd -ErrorAction SilentlyContinue
    if (-not $cmd) { return $false }
    try {
        $p = $cmd.Parameters
        $body = if ($Text) { $Text } else { $Title }
        if ($p.ContainsKey('Title') -and $p.ContainsKey('Value')) { Show-Osd -Title $Title -Value $body }
        elseif ($p.ContainsKey('Title') -and $p.ContainsKey('Text')) { Show-Osd -Title $Title -Text $body }
        elseif ($p.ContainsKey('Title')) { Show-Osd -Title $Title }
        elseif ($p.ContainsKey('Text')) { Show-Osd -Text $body }
        elseif ($p.ContainsKey('Message')) { Show-Osd -Message $body }
        else { Show-Osd $body }
        return $true
    }
    catch { Write-Dbg ('BOOST/OSD failed: ' + $_.Exception.Message); return $false }
}

function Invoke-BoostStatus([string]$Text) {
    if (Get-Command Set-Status -ErrorAction SilentlyContinue) { Set-Status $Text }
}

# 开 / 关强冷。开启时记录原风扇模式；关闭时恢复原风扇模式。
function Set-Boost([bool]$On) {
    $sec = Get-BoostWatchdogSec
    if ($On) {
        # 只有从"非强冷"进入时才采样保存值，避免重入时把 SavedFanMode 覆写成 1(Max)
        if (-not $script:Boost.Active -or $null -eq $script:Boost.SavedFanMode) {
            $s = $script:Sync.Snapshot
            if ($null -ne $s -and $null -ne $s.FanMode) {
                try { $script:Boost.SavedFanMode = [int]$s.FanMode }
                catch { $script:Boost.SavedFanMode = $null }
            }
            else { $script:Boost.SavedFanMode = $null }
        }
        $script:Boost.Active = $true
        $script:Boost.StartedAt = Get-Date
        $script:Boost.AckAt = $null
        if (Test-ReqSlotFree) {
            Request-Write -Mode 1 -Kind 'fan'
            $script:Boost.PendingMode = $null
        }
        else {
            # 槽被开机注入/其它命令占用：不顶掉，留给 Invoke-BoostTick 补发
            $script:Boost.PendingMode = 1
            Write-Dbg ('BOOST: 请求槽忙，稍后补发 FanMode=1（看门狗 {0}s）' -f $sec)
        }
        [void](Invoke-V3Osd '强冷 开' '最大风扇')
        Invoke-BoostStatus ('强冷 开（最大风扇；{0}s 未确认自动交回 EC）' -f $sec)
        Write-Dbg ('BOOST: ON  savedFan={0} watchdog={1}s' -f $script:Boost.SavedFanMode, $sec)
        return
    }

    $script:Boost.Active = $false
    $script:Boost.StartedAt = $null
    $script:Boost.AckAt = $null
    $restore = $script:Boost.SavedFanMode
    $script:Boost.PendingMode = $null
    if ($null -ne $restore) {
        if (Test-ReqSlotFree) {
            Request-Write -Mode ([int]$restore) -Kind 'fan'
            $script:Boost.SavedFanMode = $null
            Write-Dbg ('BOOST: OFF → 恢复风扇模式 {0}' -f $restore)
        }
        else {
            $script:Boost.PendingMode = [int]$restore
            Write-Dbg ('BOOST: OFF 请求槽忙，稍后补发恢复风扇模式 {0}' -f $restore)
        }
    }
    else {
        Write-Dbg 'BOOST: OFF（无已保存风扇模式，未发恢复请求）'
    }
    [void](Invoke-V3Osd '强冷 关' '已恢复原风扇')
    Invoke-BoostStatus '强冷 关（已恢复原风扇模式）'
}

# 每轮 Update-Panel 调用：快捷键、EC 确认、看门狗兜底、请求槽补发
function Invoke-BoostTick {
    if ($script:Boost.Requested) {
        $script:Boost.Requested = $false
        $script:Boost.RequestedAt = $null
        Set-Boost -On (-not [bool]$script:Boost.Active)
    }

    $now = Get-Date
    $sec = Get-BoostWatchdogSec

    if ($script:Boost.Active) {
        $s = $script:Sync.Snapshot
        # EC 读回确认：FanMode=1 即生效，撤销看门狗
        if ($null -ne $s -and $null -ne $s.FanMode) {
            try {
                if ([int]$s.FanMode -eq 1) {
                    if ($null -eq $script:Boost.AckAt) {
                        Write-Dbg ('BOOST: EC 确认 FanMode=1（{0}s）' -f [Math]::Round(($now - $script:Boost.StartedAt).TotalSeconds, 1))
                    }
                    $script:Boost.AckAt = $now
                    $script:Boost.PendingMode = $null
                }
            }
            catch { }
        }
        if ($null -eq $script:Boost.AckAt -and $null -ne $script:Boost.StartedAt) {
            $elapsed = ($now - $script:Boost.StartedAt).TotalSeconds
            if ($elapsed -ge $sec) {
                # 超时兜底：交回 EC 自动 (0)，不再恢复旧模式（避免再次把机器锁在异常模式）
                Write-Dbg ('BOOST: 看门狗超时 {0:N1}s ≥ {1}s，强制 FanMode=0 (Auto)' -f $elapsed, $sec)
                $script:Boost.Active = $false
                $script:Boost.SavedFanMode = $null
                $script:Boost.StartedAt = $null
                $script:Boost.AckAt = $null
                if (Test-ReqSlotFree) {
                    Request-Write -Mode 0 -Kind 'fan'
                    $script:Boost.PendingMode = $null
                }
                else {
                    $script:Boost.PendingMode = 0
                }
                [void](Invoke-V3Osd '强冷超时' '已交回 EC 自动')
                Invoke-BoostStatus '强冷超时兜底：风扇已交回 EC 自动（0）'
            }
        }
    }

    # 请求槽空闲时补发单条待发请求（强冷开 / 恢复原模式 / 超时兜底）
    if ($null -ne $script:Boost.PendingMode -and (Test-ReqSlotFree)) {
        $m = [int]$script:Boost.PendingMode
        $script:Boost.PendingMode = $null
        Request-Write -Mode $m -Kind 'fan'
        Write-Dbg ('BOOST: 补发 Request-Write -Mode {0} -Kind fan' -f $m)
        if (-not $script:Boost.Active -and $null -ne $script:Boost.SavedFanMode -and $m -eq [int]$script:Boost.SavedFanMode) {
            $script:Boost.SavedFanMode = $null
        }
    }
}

# 退出面板时调用：尚未恢复就恢复原风扇模式
function Stop-Boost {
    $script:Boost.Requested = $false
    $script:Boost.RequestedAt = $null
    if (-not $script:Boost.Active -and $null -eq $script:Boost.SavedFanMode -and $null -eq $script:Boost.PendingMode) { return }
    if ($script:Boost.Active -or $null -ne $script:Boost.SavedFanMode) {
        Set-Boost -On $false
    }
    # 关闭时请求槽可能被开机注入占着：最多等两轮采样（~800ms）让它腾空，
    # 仍忙则作为最后一次写操作直接发恢复，避免退出后风扇卡在 Max。
    $tries = 0
    while ($null -ne $script:Boost.PendingMode -and $tries -lt 4) {
        $tries++
        Start-Sleep -Milliseconds 200
        if (Test-ReqSlotFree) {
            $m = [int]$script:Boost.PendingMode
            $script:Boost.PendingMode = $null
            Request-Write -Mode $m -Kind 'fan'
            $script:Boost.SavedFanMode = $null
            Write-Dbg ('BOOST: 退出补发恢复风扇模式 {0}' -f $m)
            return
        }
    }
    if ($null -ne $script:Boost.SavedFanMode) {
        Write-Dbg ('BOOST: 退出时请求槽仍忙，强制最后一条恢复风扇模式 {0}' -f $script:Boost.SavedFanMode)
        Request-Write -Mode ([int]$script:Boost.SavedFanMode) -Kind 'fan'
        $script:Boost.SavedFanMode = $null
        $script:Boost.PendingMode = $null
    }
}


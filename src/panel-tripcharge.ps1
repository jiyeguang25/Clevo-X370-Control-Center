# panel-tripcharge.ps1 —— 旅途临时满充（一次性充到 100%，拔电/充满/重启恢复原窗口）
#
# 不新增 DCHU 写路径：启用/恢复都走现有 Request-Misc -Sub 'charger' → 唯一写请求槽
# → cmd 0x1E 读回校验。状态只记在 settings.json 的 TripFullCharge 键里，重启后自动兜底恢复。

$script:TripRecovered = $false

function Arm-TripFullCharge {
    if (-not (Test-ReqSlotFree)) { Set-Status '上一次写入还没完成，稍等一下再点' '#FFE3C86F'; return }
    $mi = $script:Sync.Snapshot.Misc
    $orig = @{ Enabled = 1; Start = 70; Stop = 80 }
    if ($mi) {
        $orig = @{
            Enabled = [int]$mi.ChargerEnabled
            Start   = [int]$mi.ChargerStart
            Stop    = [int]$mi.ChargerStop
        }
    }
    $script:Settings.TripFullCharge = @{
        Enabled   = 1
        StartedAt = (Get-Date).ToString('o')
        Original  = $orig
    }
    Save-Settings
    Request-Misc -Sub 'charger' -Value ([pscustomobject]@{ Mode = 'max'; Start = [int]$orig.Start; Stop = [int]$orig.Stop })
    Set-Status '旅途临时满充已开启：不限制充到 100%；拔电/充满/重启自动还原' '#FF6FE38A'
}

function Disarm-TripFullCharge([string]$Reason) {
    $t = $script:Settings.TripFullCharge
    if (-not $t -or [int]$t.Enabled -ne 1) { return $false }
    $orig = $t.Original
    $mode = if ([int]$orig.Enabled -eq 0) { 'max' }
            elseif ([int]$orig.Start -eq 70 -and [int]$orig.Stop -eq 80) { 'rec' }
            else { 'custom' }
    if (Test-ReqSlotFree) {
        Request-Misc -Sub 'charger' -Value ([pscustomobject]@{
            Mode = $mode; Start = [int]$orig.Start; Stop = [int]$orig.Stop
        })
    }
    $script:Settings.TripFullCharge = @{ Enabled = 0; StartedAt = $null; Original = $orig }
    Save-Settings
    Set-Status ('旅途临时满充已结束（{0}），已恢复原充电窗口' -f $Reason) '#FF6FE38A'
    return $true
}

function Test-TripFullChargeTick($s) {
    $t = $script:Settings.TripFullCharge
    if (-not $t -or [int]$t.Enabled -ne 1) { return }
    if (-not $script:TripRecovered) {
        $script:TripRecovered = $true
        if ($t.StartedAt) { Disarm-TripFullCharge '程序重启'; return }
    }
    $mi = $s.Misc
    $pct = if ($mi -and $mi.Battery -and $mi.Battery.Supported) { [int]$mi.Battery.Percent } else { -1 }
    if ($pct -ge 100) { Disarm-TripFullCharge '已充满 100%' }
    elseif ($mi -and -not $mi.Battery.OnAc) { Disarm-TripFullCharge '已拔电' }
    elseif ($t.StartedAt -and ((Get-Date) - [datetime]::Parse($t.StartedAt)).TotalMinutes -ge 120) {
        Disarm-TripFullCharge '120 分钟兜底'
    }
}


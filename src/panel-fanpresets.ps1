# panel-fanpresets.ps1 —— 风扇曲线预设管理（v5.0）
#
# 与现有 panel-fan.ps1 的关系：本文件**不新增任何 DCHU 写路径**。
# 预设只改 $script:FanCustom（经 Set-FanCustomSafe 夹取）并调用现成的 Request-FanCurve，
# 因此仍走唯一写请求槽 $script:Sync.Pending + block 13 读回校验 + 失败回 EC Auto。
# T1/D1、T4/D4 始终由 EC 固定，本模块只附带 T2/D2/T3/D3。

$script:BuiltInFanPresets = @(
    @{ Id = 'quiet';    Name = '静音'; T2 = 60; D2 = 45; T3 = 85; D3 = 60; BuiltIn = $true },
    @{ Id = 'balanced'; Name = '均衡'; T2 = 60; D2 = 55; T3 = 85; D3 = 75; BuiltIn = $true },
    @{ Id = 'full';     Name = '满载'; T2 = 55; D2 = 70; T3 = 80; D3 = 95; BuiltIn = $true },
    @{ Id = 'custom';   Name = '自定义'; T2 = $null; D2 = $null; T3 = $null; D3 = $null; BuiltIn = $true }
)

$script:CurvePresetPills = @(
    @{ Id = 'quiet';    Label = '静音'; Tip = '静音 · 60°C/45% · 85°C/60%（点「应用」才写 EC）' },
    @{ Id = 'balanced'; Label = '均衡'; Tip = '均衡 · 60°C/55% · 85°C/75%' },
    @{ Id = 'full';     Label = '满载'; Tip = '满载 · 55°C/70% · 80°C/95%' },
    @{ Id = 'custom';   Label = '自定义'; Tip = '保留当前 EC 曲线，用节点 ±5 微调' }
)

$script:CurvePresetSel = ''
$script:FanCurveStartup = $null
$script:CurveWarnMsg = ''

function Test-FanPresetSafe([hashtable]$p) {
    $lim = $script:FanLimits
    if ($null -eq $p.T2 -or $null -eq $p.D2 -or $null -eq $p.T3 -or $null -eq $p.D3) { return $false }
    foreach ($v in @($p.T2, $p.T3)) {
        if ($v -lt $lim.TMin -or $v -gt $lim.TMax -or ($v % $lim.Step) -ne 0) { return $false }
    }
    foreach ($v in @($p.D2, $p.D3)) {
        if ($v -lt $lim.DMin -or $v -gt $lim.DMax -or ($v % $lim.Step) -ne 0) { return $false }
    }
    return ($p.T3 -ge $p.T2 + $lim.Step -and $p.D3 -ge $p.D2)
}

function Get-CurvePreset([string]$Id) {
    foreach ($p in $script:BuiltInFanPresets) { if ($p.Id -eq $Id) { return $p } }
    if ($script:Settings.FanPresets) {
        foreach ($p in $script:Settings.FanPresets) {
            if ($p.Id -eq $Id -and (Test-FanPresetSafe $p)) { return $p }
        }
    }
    return $null
}

# 暂存一套预设到编辑器（不写 EC）。点「应用」才调用 Request-FanCurve。
function Stage-CurvePreset([string]$Id) {
    $p = Get-CurvePreset $Id
    if (-not $p) { return $false }
    $script:CurvePresetSel = $Id
    if ($p.Id -ne 'custom') {
        $src = @{ T2 = $p.T2; D2 = $p.D2; T3 = $p.T3; D3 = $p.D3 }
        [void](Set-FanCustomSafe $src)
    }
    $script:CurveWarnMsg = ''
    if ($n.CurvePresetHint) {
        $n.CurvePresetHint.Text = if ($p.Id -eq 'custom') {
            '自定义：用上面节点 ±5 微调后点「应用」'
        } else {
            ('已暂存「{0}」：{1}°C/{2}% · {3}°C/{4}%，点「应用」写 EC 并读回' -f $p.Name, $p.T2, $p.D2, $p.T3, $p.D3)
        }
    }
    if (Get-Command Update-Panel -ErrorAction SilentlyContinue) { Update-Panel }
    return $true
}

function Apply-CurvePreset {
    if (-not (Test-ReqSlotFree)) { Set-Status '上一次写入还没完成，稍等一下再点' '#FFE3C86F'; return }
    $s = $script:Sync.Snapshot
    if ($s -and $null -ne $s.CpuTemp -and [int]$s.CpuTemp -ge 95 -and $script:CurvePresetSel -ne 'custom') {
        Set-Status 'CPU ≥95°C，切预设可能欠冷；建议先切「自动」' '#FFE38A6F'
        $script:CurveWarnMsg = '高温时应用预设可能欠冷，建议先切「自动」'
        return
    }
    $script:CurveWarnMsg = ''
    Request-FanCurve
    if ($n.CurvePresetHint) { $n.CurvePresetHint.Text = '正在写入所选曲线并读回校验…' }
}

# 把当前 4 个节点另存为自定义方案（最多 3 个，同名覆盖），供重启后 Get-CurvePreset 加载
function Save-CurvePreset {
    if (-not $script:Settings.FanPresets) { $script:Settings.FanPresets = @() }
    $cur = @{
        Id = 'user1'; Name = '我的方案'
        T2 = [int]$script:FanCustom.T2; D2 = [int]$script:FanCustom.D2
        T3 = [int]$script:FanCustom.T3; D3 = [int]$script:FanCustom.D3
        BuiltIn = $false
    }
    if (-not (Test-FanPresetSafe $cur)) { Set-Status '当前节点不合法，无法保存' '#FFE38A6F'; return }
    $list = @($script:Settings.FanPresets | Where-Object { $_.Id -ne 'user1' })
    if ($list.Count -ge 3) { $list = @($list | Select-Object -Skip 1) }
    $list += $cur
    $script:Settings.FanPresets = $list
    Save-Settings
    Set-Status ('已另存「我的方案」：{0}°C/{1}% · {2}°C/{3}%' -f $cur.T2, $cur.D2, $cur.T3, $cur.D3) '#FF6FE38A'
}

# 重置回打开面板时从 EC 读到的那条曲线（走同一写请求槽，不直接调底层）
function Reset-CurveToStartup {
    if (-not $script:FanCurveStartup) { Set-Status '还没有 EC 曲线基线，无法重置' '#FFE38A6F'; return }
    if (-not (Test-ReqSlotFree)) { Set-Status '上一次写入还没完成，稍等一下再点' '#FFE3C86F'; return }
    [void](Set-FanCustomSafe $script:FanCurveStartup)
    $script:CurvePresetSel = 'custom'
    $script:CurveWarnMsg = ''
    Request-FanCurve
    if ($n.CurvePresetHint) { $n.CurvePresetHint.Text = '已恢复开机时的 EC 曲线并写入校验…' }
}

# 曲线上的悬停提示（节点读数），由 Update-CurveChart 调用；纯只读
function New-CurvePointTip([double]$t, [double]$d) {
    return ('{0:N0}°C → {1:N0}%（仅 T2/D2、T3/D3 可调，T1/D4 由 EC 固定）' -f $t, $d)
}


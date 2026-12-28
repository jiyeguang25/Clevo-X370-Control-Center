# panel-devsummary.ps1 —— 快捷设备页：Windows 电源计划 + 只读显示刷新率摘要（v5.0）
#
# 纯只读查询 + powercfg /S 切换系统电源计划（与 DCHU 电源模式完全独立，互不覆盖）。
# 只在打开「快捷设备」页时取一次，绝不进 400ms 采样循环。

$script:PowerPlanPills = @(
    @{ Id = 'saver';    Label = '节能';   Guid = 'a1841308-3541-4fab-bc81-f71556f20b4a' },
    @{ Id = 'balanced'; Label = '平衡';   Guid = '381b4222-f694-41f0-9685-ff5bb260df2e' },
    @{ Id = 'high';     Label = '高性能'; Guid = '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c' }
)
$script:PowerPlanSel = ''
$script:DevSummaryLoaded = $false

function Get-ActivePowerPlanId {
    try {
        $out = & powercfg /GETACTIVESCHEME 2>$null
        $m = [regex]::Match(($out -join ' '), '([0-9a-fA-F-]{36})')
        if ($m.Success) {
            foreach ($p in $script:PowerPlanPills) {
                if ($p.Guid -eq $m.Groups[1].Value.ToLower()) { return $p.Id }
            }
        }
    }
    catch { }
    return ''
}

function Set-ActivePowerPlan([string]$Id) {
    $p = $script:PowerPlanPills | Where-Object { $_.Id -eq $Id } | Select-Object -First 1
    if (-not $p) { return }
    try {
        & powercfg /S $p.Guid 2>$null | Out-Null
        $script:PowerPlanSel = $Id
        Set-Status ('Windows 电源计划已切到「{0}」（不影响 DCHU 电源模式）' -f $p.Label) '#FF6FE38A'
    }
    catch { Set-Status ('切换电源计划失败：' + $_.Exception.Message) '#FFE38A6F' }
}

function Update-DevSummary {
    if ($script:DevSummaryLoaded) { return }
    $script:DevSummaryLoaded = $true
    $script:PowerPlanSel = Get-ActivePowerPlanId
    if ($n.DispRefresh) {
        try {
            $vc = Get-CimInstance Win32_VideoController -ErrorAction Stop | Where-Object { $_.CurrentHorizontalResolution -gt 0 } | Select-Object -First 1
            if ($vc -and $vc.CurrentRefreshRate -gt 0) {
                $n.DispRefresh.Text = ('{0} Hz · {1}×{2}（{3}）' -f [int]$vc.CurrentRefreshRate, `
                    [int]$vc.CurrentHorizontalResolution, [int]$vc.CurrentVerticalResolution, [string]$vc.Name)
            }
            else { $n.DispRefresh.Text = '只读刷新率未由驱动上报' }
        }
        catch { $n.DispRefresh.Text = '只读刷新率查询失败' }
    }
}

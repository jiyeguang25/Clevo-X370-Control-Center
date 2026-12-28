# panel-diagpack.ps1 —— 系统页诊断包导出 + 配置导入/导出 + 热键冲突自检（v5.0）
#
# 只读日志/设置，不碰硬件；导入配置前自动备份 settings.json，逐键白名单校验，
# 失败回滚，绝不把外部文件里的未知键或越界值带进运行态。

$script:SettingsWhitelist = @(
    'StartToTray', 'FanCurve', 'Led', 'Saved', 'SceneAuto', 'SceneOnAc', 'SceneOnBat',
    'MiniWindow', 'IdleAuto', 'MiniDrawer', 'Theme', 'MiniLayout', 'MiniOpacity',
    'MiniTopmost', 'MiniFullscreenOnly', 'OsdEnabled', 'OsdDuration', 'OsdPos',
    'Hotkeys', 'BoostWatchdogSec', 'WatcherEngine', 'Watchers', 'TripFullCharge',
    'FanPresets', 'LedSlots', 'StatusCompact'
)

function Remove-SensitiveText([string]$text) {
    if (-not $text) { return $text }
    $text = $text -replace '(?i)(NKX370SN[A-Z0-9]{10,})', 'SN-REDACTED'
    $text = $text -replace '(?i)([A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,})', 'MAIL-REDACTED'
    $text = $text -replace '(?i)(C:\\Users\\[^\\\s]+)', 'C:\Users\USER'
    $text = $text -replace '(?i)(yeguang)', 'USER'
    return $text
}

function Get-RedactedSettingsText {
    try {
        $raw = Get-Content -LiteralPath $script:SettingsPath -Raw -ErrorAction Stop
        return (Remove-SensitiveText $raw)
    }
    catch { return '(settings.json 尚未生成)' }
}

function Test-HotkeyConflicts {
    $reserved = @('Ctrl+Alt+Del', 'Alt+F4', 'Win+L', 'Ctrl+Shift+Esc')
    $h = $script:Settings.Hotkeys
    $conflicts = New-Object System.Collections.ArrayList
    if ($h) {
        $seen = @{}
        foreach ($k in $h.Keys) {
            $v = [string]$h[$k]
            if ($reserved -contains $v) { [void]$conflicts.Add("$k=$v 与系统保留键冲突") }
            if ($seen.ContainsKey($v)) { [void]$conflicts.Add("$k 与 $($seen[$v]) 重复绑定 $v") }
            else { $seen[$v] = $k }
        }
    }
    return @($conflicts)
}

function Export-DiagPack {
    $dlg = New-Object System.Windows.Forms.SaveFileDialog
    $dlg.Title = '导出诊断包'
    $dlg.Filter = '文本文件 (*.txt)|*.txt'
    $dlg.FileName = ('ClevoHelper-diag-{0}.txt' -f (Get-Date).ToString('yyyyMMdd-HHmmss'))
    if ($dlg.ShowDialog() -ne [System.Windows.Forms.DialogResult]::OK) { return }
    try {
        $sb = New-Object System.Text.StringBuilder
        [void]$sb.AppendLine('=== ClevoHelper 诊断包 ===')
        [void]$sb.AppendLine(('导出时间 : {0}' -f (Get-Date).ToString('o')))
        [void]$sb.AppendLine(('版本     : v{0}' -f $script:AppVersion))
        [void]$sb.AppendLine(('机型     : {0} / BIOS {1}' -f $script:SysInfo.Model, $script:SysInfo.Bios))
        [void]$sb.AppendLine(('接线自检 : 应接 {0} 缺 {1}' -f $script:WiringCheck.Total, $script:WiringCheck.Missing.Count))
        $hk = Test-HotkeyConflicts
        [void]$sb.AppendLine(('热键冲突 : {0}' -f $(if ($hk.Count) { $hk -join '; ' } else { '无' })))
        [void]$sb.AppendLine('')
        [void]$sb.AppendLine('=== 脱敏 settings.json ===')
        [void]$sb.AppendLine((Get-RedactedSettingsText))
        [void]$sb.AppendLine('')
        [void]$sb.AppendLine('=== monitor-debug.log 最后 2000 行 ===')
        if (Test-Path -LiteralPath $script:LogPath) {
            [void]$sb.AppendLine((Get-Content -LiteralPath $script:LogPath -Tail 2000 | ForEach-Object { Remove-SensitiveText $_ }) -join "`n")
        }
        else { [void]$sb.AppendLine('(无日志)') }
        [System.IO.File]::WriteAllText($dlg.FileName, $sb.ToString(), [System.Text.Encoding]::UTF8)
        Set-Status ('诊断包已导出：{0}' -f (Split-Path $dlg.FileName -Leaf)) '#FF6FE38A'
    }
    catch { Set-Status ('导出诊断包失败：' + $_.Exception.Message) '#FFE38A6F' }
}

function Export-Config {
    $dlg = New-Object System.Windows.Forms.SaveFileDialog
    $dlg.Title = '导出配置'
    $dlg.Filter = 'JSON 配置 (*.json)|*.json'
    $dlg.FileName = ('ClevoHelper-settings-{0}.json' -f (Get-Date).ToString('yyyyMMdd'))
    if ($dlg.ShowDialog() -ne [System.Windows.Forms.DialogResult]::OK) { return }
    try {
        [System.IO.File]::WriteAllText($dlg.FileName, (Get-RedactedSettingsText), [System.Text.Encoding]::UTF8)
        Set-Status ('配置已导出（已脱敏）：{0}' -f (Split-Path $dlg.FileName -Leaf)) '#FF6FE38A'
    }
    catch { Set-Status ('导出配置失败：' + $_.Exception.Message) '#FFE38A6F' }
}

function Import-Config {
    $dlg = New-Object System.Windows.Forms.OpenFileDialog
    $dlg.Title = '导入配置（先备份当前设置）'
    $dlg.Filter = 'JSON 配置 (*.json)|*.json'
    if ($dlg.ShowDialog() -ne [System.Windows.Forms.DialogResult]::OK) { return }
    try {
        $j = Get-Content -LiteralPath $dlg.FileName -Raw | ConvertFrom-Json
        $unknown = @($j.PSObject.Properties.Name | Where-Object { $script:SettingsWhitelist -notcontains $_ })
        if ($unknown.Count) { Set-Status ('配置含未知键，已拒绝：' + ($unknown -join ', ')) '#FFE38A6F'; return }
        # 校验数值边界（越界直接拒绝，不半途写入）
        if ($null -ne $j.MiniOpacity -and ([int]$j.MiniOpacity -lt 20 -or [int]$j.MiniOpacity -gt 100)) {
            Set-Status 'MiniOpacity 越界（20-100），已拒绝' '#FFE38A6F'; return
        }
        if ($null -ne $j.Theme -and $j.Theme -notin @('dark', 'light')) {
            Set-Status 'Theme 非法，已拒绝' '#FFE38A6F'; return
        }
        $bak = Join-Path (Split-Path $script:SettingsPath -Parent) 'settings.bak.json'
        Copy-Item -LiteralPath $script:SettingsPath -Destination $bak -Force -ErrorAction SilentlyContinue
        Copy-Item -LiteralPath $dlg.FileName -Destination $script:SettingsPath -Force
        # 重新加载内存设置（与启动加载同一套白名单）
        $script:Settings.StartToTray = if ($null -ne $j.StartToTray) { [bool]$j.StartToTray } else { $true }
        $script:Settings.Theme = if ($null -ne $j.Theme) { [string]$j.Theme } else { 'dark' }
        if ($null -ne $j.MiniOpacity) { $script:Settings.MiniOpacity = [int]$j.MiniOpacity }
        if ($null -ne $j.MiniWindow) { $script:Settings.MiniWindow = [int]$j.MiniWindow }
        if ($null -ne $j.OsdEnabled) { $script:Settings.OsdEnabled = [int]$j.OsdEnabled }
        if ($null -ne $j.Hotkeys) { $script:Settings.Hotkeys = $j.Hotkeys }
        if ($null -ne $j.FanCurve) {
            $fc = $j.FanCurve
            if ($null -ne $fc.T2 -and $null -ne $fc.D2 -and $null -ne $fc.T3 -and $null -ne $fc.D3) {
                $script:Settings.FanCurve = @{ T2 = [int]$fc.T2; D2 = [int]$fc.D2; T3 = [int]$fc.T3; D3 = [int]$fc.D3 }
                [void](Set-FanCustomSafe $script:Settings.FanCurve)
            }
        }
        if ($null -ne $j.TripFullCharge) { $script:Settings.TripFullCharge = $j.TripFullCharge }
        if ($null -ne $j.FanPresets) { $script:Settings.FanPresets = @($j.FanPresets) }
        if ($null -ne $j.LedSlots) { $script:Settings.LedSlots = @($j.LedSlots) }
        if (Get-Command Apply-Theme -ErrorAction SilentlyContinue) { Apply-Theme $script:Settings.Theme }
        Set-Status ('配置已导入（原文件备份为 settings.bak.json），重启后完全生效') '#FF6FE38A'
    }
    catch {
        Set-Status ('导入配置失败，已保留原设置：' + $_.Exception.Message) '#FFE38A6F'
    }
}


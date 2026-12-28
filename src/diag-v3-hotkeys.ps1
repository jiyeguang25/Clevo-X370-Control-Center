# diag-v3-hotkeys.ps1 —— 全局热键 + 托盘小窗反馈独立 STA 验证脚本（v5.3，OSD 已移除）
#
# 用法：powershell.exe -STA -NoProfile -ExecutionPolicy Bypass -File src\diag-v3-hotkeys.ps1
# 只造 mock 请求槽与日志，不载入 ClevoHelper.ps1，不触碰真实 EC / settings.json。

[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

$here = $PSScriptRoot
$hkFile = Join-Path $here 'panel-hotkeys.ps1'
$diagFile = $PSCommandPath

function Assert-True([bool]$Ok, [string]$Name, [string]$Detail = '') {
    if ($Ok) { Write-Host ('  PASS  ' + $Name + $(if ($Detail) { ' — ' + $Detail } else { '' })) }
    else {
        Write-Host ('  FAIL  ' + $Name + $(if ($Detail) { ' — ' + $Detail } else { '' })) -ForegroundColor Red
        $script:DiagFailures++
    }
}
$script:DiagFailures = 0

Write-Host '[0] PowerShell 语法解析'
foreach ($f in @($hkFile, $diagFile)) {
    $errs = $null
    $null = [System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
    Assert-True ($errs.Count -eq 0) ('Parse ' + (Split-Path $f -Leaf)) ('errors=' + $errs.Count)
}
Assert-True (-not (Test-Path (Join-Path $here 'panel-osd.ps1'))) 'panel-osd.ps1 已移除'

$tmp = Join-Path $env:TEMP ('clevohk-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp -Force | Out-Null
$script:SettingsPath = Join-Path $tmp 'settings.json'
$script:LogPath = Join-Path $tmp 'diag.log'
$script:Settings = @{}
$script:Win = $null
$script:Boot = @{}
$script:Sync = [hashtable]::Synchronized(@{ Pending = $null })
$n = @{ StatusText = [pscustomobject]@{ Text = ''; Foreground = $null } }
$script:MiniShown = 0
$script:LogLines = New-Object System.Collections.Generic.List[string]

function Write-Dbg([string]$m) {
    $script:LogLines.Add($m)
    try { Add-Content -LiteralPath $script:LogPath -Value $m -Encoding UTF8 } catch { }
}
function Save-Settings { ($script:Settings | ConvertTo-Json -Depth 8) | Set-Content -LiteralPath $script:SettingsPath -Encoding UTF8 }
function Set-Status { param([string]$Text, [string]$Color = '') }
function Request-Write {
    param([int]$Mode, [string]$Kind, [switch]$Startup)
    $script:Sync.Pending = [pscustomobject]@{ Mode = $Mode; Kind = $Kind; Startup = [bool]$Startup; At = (Get-Date) }
    $n.StatusText.Text = '正在切换…'
}
function Show-MiniWindow { $script:MiniShown++ }

. $hkFile

Write-Host '[1] 默认设置与初始化'
Assert-True (-not $script:Settings.ContainsKey('OsdEnabled')) 'OsdEnabled 默认键已移除'
Assert-True ([int]$script:Settings.Hotkeys.Enabled -eq 0) 'Hotkeys.Enabled 默认 0（关闭）'
Assert-True ($script:Settings.Hotkeys['Ctrl+Alt+4'] -eq 'Power:2') 'Ctrl+Alt+4 -> 性能(2)'
$init = Initialize-V3Hotkeys
Assert-True ($init.HotkeysEnabled -eq 0) 'Initialize-V3Hotkeys 不自动装钩子'
Assert-True (-not $init.PSObject.Properties.Name.Contains('OsdEnabled')) '初始化结果不含 OsdEnabled'

Write-Host '[2] WH_KEYBOARD_LL 安装/卸载'
for ($i = 1; $i -le 3; $i++) {
    $s = Start-GlobalHotkeys
    $installed = [ClevoHelper.V3.HotkeyNative]::IsInstalled
    $u = Stop-GlobalHotkeys
    $removed = -not [ClevoHelper.V3.HotkeyNative]::IsInstalled
    Assert-True ($s -and $installed -and $u -and $removed) ('安装/卸载循环 #' + $i)
}
$on = Set-GlobalHotkeys -On $true
Assert-True ($on -and [ClevoHelper.V3.HotkeyNative]::IsInstalled -and [int]$script:Settings.Hotkeys.Enabled -eq 1) 'Set-GlobalHotkeys -On $true'
$beforeCb = $script:HotkeyState.CallbackCount
[ClevoHelper.V3.HotkeyNative]::SimulateKeyDown(0x31, 0, 0)
Assert-True ($script:HotkeyState.CallbackCount -eq ($beforeCb + 1)) '托管 Action 回调链路可达'
$off = Set-GlobalHotkeys -On $false
Assert-True ($off -and -not [ClevoHelper.V3.HotkeyNative]::IsInstalled -and [int]$script:Settings.Hotkeys.Enabled -eq 0) 'Set-GlobalHotkeys -On $false'
Assert-True (Test-Path -LiteralPath $script:SettingsPath) 'Set-GlobalHotkeys 持久化到临时 settings.json'

$script:Settings.Hotkeys = [pscustomobject]@{ Enabled = 0; 'Ctrl+Alt+9' = 'Power:2' }
Initialize-V3HotkeySettings
Assert-True ($script:Settings.Hotkeys['Ctrl+Alt+9'] -eq 'Power:2') 'PSCustomObject 设置加载不丢自定义键位'
Assert-True ($script:Settings.Hotkeys['Ctrl+Alt+4'] -eq 'Power:2') 'PSCustomObject 设置加载补齐默认键位'

Write-Host '[3] 防抖与热键动作（托盘小窗反馈）'
$now = [long](Get-HotkeyNowMs)
Assert-True ($now -gt 1000) ('Get-HotkeyNowMs 单调时钟=' + $now)
Assert-True (Test-HotkeyDebounce 'Ctrl+Alt+4' $now) '首次触发允许'
Assert-True (-not (Test-HotkeyDebounce 'Ctrl+Alt+4' ($now + 299))) '299ms 内重复被拦'
Assert-True (Test-HotkeyDebounce 'Ctrl+Alt+4' ($now + 301)) '301ms 后允许'
Assert-True (Test-HotkeyDebounce 'Ctrl+Alt+3' ($now + 301)) '不同组合键互不影响'

$script:Sync.Pending = $null
$beforeMini = $script:MiniShown
$r = Invoke-HotkeyBinding -Combo 'Ctrl+Alt+4' -Binding 'Power:2'
Assert-True ($r -and $script:Sync.Pending.Mode -eq 2 -and $script:Sync.Pending.Kind -eq 'power') 'Power:2 走 Request-Write 请求槽'
Assert-True ($script:MiniShown -eq $beforeMini + 1) '热键触发托盘监控小窗（无 OSD）'

$script:Sync.Pending = [pscustomobject]@{ Mode = 0; Kind = 'fan'; Startup = $false; At = (Get-Date) }
$r2 = Invoke-HotkeyBinding -Combo 'Ctrl+Alt+1' -Binding 'Power:1'
Assert-True (-not $r2 -and $script:Sync.Pending.Kind -eq 'fan') '请求槽占用时跳过，不覆盖既有请求'
$script:Sync.Pending = $null

$script:Boost = @{ Requested = $false; Active = $false }
[void](Invoke-HotkeyBinding -Combo 'Ctrl+Alt+F' -Binding 'Boost')
Assert-True ([bool]$script:Boost.Requested) 'Boost 置 Requested=true 触发标志'
$script:Boost.Requested = $false
$script:Boost.Active = $true
[void](Invoke-HotkeyBinding -Combo 'Ctrl+Alt+F' -Binding 'Boost')
Assert-True ([bool]$script:Boost.Requested) 'Active=true 时仍可触发关闭请求'

$r3 = Invoke-HotkeyBinding -Combo 'Ctrl+Alt+M' -Binding 'Panel'
Assert-True $r3 'Panel 绑定唤出托盘监控小窗'

$script:Win = New-Object System.Windows.Window
$init2 = Initialize-V3Hotkeys
Assert-True $script:V3CleanupAttached 'Initialize-V3Hotkeys 挂接 Closed 清理'
$script:Win.Close()
Assert-True (-not [ClevoHelper.V3.HotkeyNative]::IsInstalled) 'Closed 时卸载钩子'
$script:Win = $null

Write-Host ''
if ($script:DiagFailures -eq 0) {
    Write-Host ('ALL PASS  (log: ' + $script:LogPath + ')') -ForegroundColor Green
    exit 0
}
else {
    Write-Host ('FAILED: ' + $script:DiagFailures + ' check(s)  (log: ' + $script:LogPath + ')') -ForegroundColor Red
    exit 1
}

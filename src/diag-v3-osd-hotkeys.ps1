# diag-v3-osd-hotkeys.ps1 —— v3.0 OSD / 全局热键独立 STA 验证脚本
#
# 用法：powershell.exe -STA -NoProfile -ExecutionPolicy Bypass -File src\diag-v3-osd-hotkeys.ps1
# 只造 mock 请求槽与日志，不载入 ClevoHelper.ps1，不触碰真实 EC / settings.json。
# 覆盖：语法解析、OSD 显隐/计时/复用/样式/位置/开关、热键安装卸载/防抖/绑定派发。

[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

$here = $PSScriptRoot
$osdFile = Join-Path $here 'panel-osd.ps1'
$hkFile  = Join-Path $here 'panel-hotkeys.ps1'
$diagFile = $PSCommandPath

function Assert-True([bool]$Ok, [string]$Name, [string]$Detail = '') {
    if ($Ok) { Write-Host ('  PASS  ' + $Name + $(if ($Detail) { ' — ' + $Detail } else { '' })) }
    else {
        Write-Host ('  FAIL  ' + $Name + $(if ($Detail) { ' — ' + $Detail } else { '' })) -ForegroundColor Red
        $script:DiagFailures++
    }
}
$script:DiagFailures = 0

# ---------- 0. 语法解析 ----------
Write-Host '[0] PowerShell 语法解析'
foreach ($f in @($osdFile, $hkFile, $diagFile)) {
    $errs = $null
    $null = [System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
    Assert-True ($errs.Count -eq 0) ('Parse ' + (Split-Path $f -Leaf)) ('errors=' + $errs.Count)
    if ($errs.Count) { $errs | ForEach-Object { Write-Host ('    ' + $_.Message) -ForegroundColor Red } }
}

# ---------- mock 环境 ----------
$tmp = Join-Path $env:TEMP ('clevov3-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp -Force | Out-Null
$script:SettingsPath = Join-Path $tmp 'settings.json'
$script:LogPath = Join-Path $tmp 'diag.log'
$script:Settings = @{}
$script:Win = $null
$script:Boot = @{}
$script:Sync = [hashtable]::Synchronized(@{ Pending = $null })
$n = @{ StatusText = [pscustomobject]@{ Text = ''; Foreground = $null } }
$script:LogLines = New-Object System.Collections.Generic.List[string]

function Write-Dbg([string]$m) {
    $script:LogLines.Add($m)
    try { Add-Content -LiteralPath $script:LogPath -Value $m -Encoding UTF8 } catch { }
}
function Save-Settings {
    ($script:Settings | ConvertTo-Json -Depth 8) | Set-Content -LiteralPath $script:SettingsPath -Encoding UTF8
}
function Request-Write {
    param([int]$Mode, [string]$Kind, [switch]$Startup)
    $script:Sync.Pending = [pscustomobject]@{ Mode = $Mode; Kind = $Kind; Startup = [bool]$Startup; At = (Get-Date) }
    $n.StatusText.Text = '正在切换…'
}
function Pump-Dispatcher([int]$Ms) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $d = [System.Windows.Threading.Dispatcher]::CurrentDispatcher
    while ($sw.ElapsedMilliseconds -lt $Ms) {
        [void]$d.Invoke([System.Action]{}, [System.Windows.Threading.DispatcherPriority]::Background)
        Start-Sleep -Milliseconds 20
    }
}

. $osdFile
. $hkFile

# ---------- 1. 默认设置 ----------
Write-Host '[1] 默认设置与初始化'
Assert-True ([int]$script:Settings.OsdEnabled -eq 1) 'OsdEnabled 默认 1'
Assert-True ([int]$script:Settings.OsdDuration -eq 2) 'OsdDuration 默认 2'
Assert-True ($script:Settings.OsdPos -eq 'top') "OsdPos 默认 'top'"
Assert-True ([int]$script:Settings.Hotkeys.Enabled -eq 0) 'Hotkeys.Enabled 默认 0（关闭）'
Assert-True ($script:Settings.Hotkeys['Ctrl+Alt+4'] -eq 'Power:2') 'Ctrl+Alt+4 -> 性能(2)'

$init = Initialize-V3OsdHotkeys
Assert-True ($init.HotkeysEnabled -eq 0) 'Initialize-V3OsdHotkeys 不自动装钩子'

# ---------- 2. OSD 显示 / 动画 / 计时关闭 ----------
Write-Host '[2] OSD 显示、样式与计时关闭'
$ok = Show-Osd -Title '电源模式' -Value '性能' -Sub 'CPU 122W · 风扇 100%' -DurationSec 0.6
Assert-True $ok 'Show-Osd 返回 true'
Assert-True (Test-OsdVisible) 'Test-OsdVisible = true'
$st = Get-OsdState
Assert-True ($st.Title -eq '电源模式' -and $st.Value -eq '性能' -and $st.Sub -eq 'CPU 122W · 风扇 100%') '标题/数值/副标题正确'
Assert-True (-not $script:OsdWin.ShowActivated) 'ShowActivated = false（不抢焦点）'
$wantBits = 0x20 -bor 0x08000000 -bor 0x80
Assert-True (($st.StyleBits -band $wantBits) -eq $wantBits) ('WS_EX_TRANSPARENT|NOACTIVATE|TOOLWINDOW = 0x{0:X}' -f $st.StyleBits)
Pump-Dispatcher 220
$st2 = Get-OsdState
Assert-True ($st2.Opacity -gt 0.95) ('淡入完成 Opacity=' + $st2.Opacity)

# 复用同一窗口并重置计时器
$firstWin = $script:OsdWin
$ok2 = Show-Osd -Title '电源模式' -Value '均衡' -DurationSec 0.6
Assert-True ($ok2 -and [object]::ReferenceEquals($firstWin, $script:OsdWin) -and (Get-OsdState).Value -eq '均衡') '复用同一窗口并更新内容'
Pump-Dispatcher 1100
Assert-True (-not (Test-OsdVisible)) '计时+淡出后自动关闭'
Assert-True ([double]$script:OsdWin.Opacity -eq 0) '关闭后 Opacity=0'

# ---------- 3. OSD 位置 / 开关 ----------
Write-Host '[3] OSD 位置与开关'
$script:Settings.OsdPos = 'bottom-right'
[void](Show-Osd -Title '强冷' -Value '开启' -DurationSec 0.5)
$wa = [System.Windows.SystemParameters]::WorkArea
$brOk = ($script:OsdWin.Left -ge $wa.Right - 340) -and ($script:OsdWin.Top -ge $wa.Bottom - 200)
Assert-True $brOk ('bottom-right 定位 Left={0} Top={1}' -f $script:OsdWin.Left, $script:OsdWin.Top)
[void](Set-Osd -Off)
Assert-True (-not (Test-OsdVisible)) 'Set-Osd -Off 立即隐藏'
Assert-True (-not (Show-Osd -Value '不应显示')) 'OsdEnabled=0 时 Show-Osd 返回 false'
[void](Set-Osd -On -DurationSec 2 -Pos 'top')
Assert-True ([int]$script:Settings.OsdEnabled -eq 1 -and $script:Settings.OsdPos -eq 'top') 'Set-Osd -On 恢复'
Close-Osd
Assert-True (-not (Test-OsdVisible) -and $null -eq $script:OsdWin) 'Close-Osd 释放窗口'

# ---------- 4. WH_KEYBOARD_LL 安装/卸载 ----------
Write-Host '[4] WH_KEYBOARD_LL 安装/卸载'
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
Assert-True ($script:HotkeyState.CallbackCount -eq ($beforeCb + 1)) '托管 Action 回调链路可达（未注入真实按键）'
$off = Set-GlobalHotkeys -On $false
Assert-True ($off -and -not [ClevoHelper.V3.HotkeyNative]::IsInstalled -and [int]$script:Settings.Hotkeys.Enabled -eq 0) 'Set-GlobalHotkeys -On $false'
Assert-True (Test-Path -LiteralPath $script:SettingsPath) 'Set-GlobalHotkeys 持久化到临时 settings.json'

# 从 JSON 读回（PSCustomObject）时保留用户自定义键位
$script:Settings.Hotkeys = [pscustomobject]@{ Enabled = 0; 'Ctrl+Alt+9' = 'Power:2' }
Initialize-V3HotkeySettings
Assert-True ($script:Settings.Hotkeys['Ctrl+Alt+9'] -eq 'Power:2') 'PSCustomObject 设置加载不丢自定义键位'
Assert-True ($script:Settings.Hotkeys['Ctrl+Alt+4'] -eq 'Power:2') 'PSCustomObject 设置加载补齐默认键位'

# ---------- 5. 防抖与绑定派发（mock 请求槽） ----------
Write-Host '[5] 防抖与热键动作'
$now = [long](Get-HotkeyNowMs)
Assert-True ($now -gt 1000) ('Get-HotkeyNowMs 单调时钟=' + $now)
Assert-True (Test-HotkeyDebounce 'Ctrl+Alt+4' $now) '首次触发允许'
Assert-True (-not (Test-HotkeyDebounce 'Ctrl+Alt+4' ($now + 299))) '299ms 内重复被拦'
Assert-True (Test-HotkeyDebounce 'Ctrl+Alt+4' ($now + 301)) '301ms 后允许'
Assert-True (Test-HotkeyDebounce 'Ctrl+Alt+3' ($now + 301)) '不同组合键互不影响'

$script:Sync.Pending = $null
$r = Invoke-HotkeyBinding -Combo 'Ctrl+Alt+4' -Binding 'Power:2'
Assert-True ($r -and $script:Sync.Pending.Mode -eq 2 -and $script:Sync.Pending.Kind -eq 'power') 'Power:2 走 Request-Write 请求槽'
Assert-True (Test-OsdVisible -and (Get-OsdState).Value -eq '性能') '电源模式切换触发 OSD'
Close-Osd

# 请求槽占用时不能覆盖
$script:Sync.Pending = [pscustomobject]@{ Mode = 0; Kind = 'fan'; Startup = $false; At = (Get-Date) }
$r2 = Invoke-HotkeyBinding -Combo 'Ctrl+Alt+1' -Binding 'Power:1'
Assert-True (-not $r2 -and $script:Sync.Pending.Kind -eq 'fan') '请求槽占用时跳过，不覆盖既有请求'
$script:Sync.Pending = $null

$script:Boost = @{ Requested = $false; Active = $false }
[void](Invoke-HotkeyBinding -Combo 'Ctrl+Alt+F' -Binding 'Boost')
Assert-True ([bool]$script:Boost.Requested) 'Boost 置 Requested=true 触发标志'
Assert-True ((Get-OsdState).Value -eq '开启') 'Boost OSD 按 Active 预览「开启」'
# 模拟 panel-boost.ps1 消费标志并打开强冷
$script:Boost.Requested = $false
$script:Boost.Active = $true
[void](Invoke-HotkeyBinding -Combo 'Ctrl+Alt+F' -Binding 'Boost')
Assert-True ([bool]$script:Boost.Requested -and (Get-OsdState).Value -eq '关闭') 'Active=true 时 OSD 预览「关闭」'
Close-Osd

# Show-MiniWindow 不存在时安全跳过
$r3 = Invoke-HotkeyBinding -Combo 'Ctrl+Alt+M' -Binding 'Panel'
Assert-True (-not $r3) 'Panel 无窗口时安全跳过不抛异常'

# 模拟主窗口 Closed 的清理链路
$script:Win = New-Object System.Windows.Window
$init2 = Initialize-V3OsdHotkeys
Assert-True $script:V3CleanupAttached 'Initialize-V3OsdHotkeys 挂接 Closed 清理'
$script:Win.Close()
Assert-True (-not [ClevoHelper.V3.HotkeyNative]::IsInstalled -and -not (Test-OsdVisible)) 'Closed 时卸载钩子并关闭 OSD'
$script:Win = $null

# ---------- 汇总 ----------
Write-Host ''
if ($script:DiagFailures -eq 0) {
    Write-Host ('ALL PASS  (log: ' + $script:LogPath + ')') -ForegroundColor Green
    exit 0
}
else {
    Write-Host ('FAILED: ' + $script:DiagFailures + ' check(s)  (log: ' + $script:LogPath + ')') -ForegroundColor Red
    exit 1
}

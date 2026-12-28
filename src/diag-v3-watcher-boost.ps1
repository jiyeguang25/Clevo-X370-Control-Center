# diag-v3-watcher-boost.ps1 —— v3 强冷 / 自动化规则独立测试（不碰真实 EC）
#
# 用法（STA）：
#   powershell.exe -STA -NoProfile -ExecutionPolicy Bypass -File src\diag-v3-watcher-boost.ps1
#
# 用伪造快照与 mock Request-Write / Invoke-MiniNotify / Show-MiniWindow / Save-Settings
# 验证：规则触发、any/all 判定、冷却期不重复、强冷开关与恢复、超时兜底、串行请求槽。

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot

# ---- 语法检查 ------------------------------------------------------------------
$parseOk = $true
foreach ($m in @('panel-boost.ps1', 'panel-watcher.ps1')) {
    $path = Join-Path $root $m
    $tok = $null; $errs = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile($path, [ref]$tok, [ref]$errs)
    Write-Host ('PARSE {0}: {1} error(s)' -f $m, $errs.Count)
    if ($errs.Count -gt 0) {
        $parseOk = $false
        $errs | ForEach-Object { Write-Host ('  L{0}: {1}' -f $_.Extent.StartLineNumber, $_.Message) }
    }
}
if (-not $parseOk) { exit 1 }

# ---- 隔离环境：设置/日志都指向临时文件，绝不改仓库 settings.json -----------------
$script:Test = @{
    Pass = 0; Fail = 0; Writes = @(); Notifies = @(); Status = @(); Logs = @(); Mini = 0
}
$tmp = Join-Path $env:TEMP 'diag-v3-watcher-boost'
if (-not (Test-Path -LiteralPath $tmp)) { New-Item -ItemType Directory -Path $tmp -Force | Out-Null }
$script:SettingsPath = Join-Path $tmp 'settings.json'
$script:LogPath = Join-Path $tmp 'monitor-debug.log'
$script:Settings = @{ BoostWatchdogSec = 15; Watchers = @() }
$script:Sync = [hashtable]::Synchronized(@{ Pending = $null; Snapshot = $null; WantMisc = $false })

function Assert-True([bool]$Cond, [string]$Name) {
    if ($Cond) { $script:Test.Pass++; Write-Host ('  PASS  ' + $Name) }
    else { $script:Test.Fail++; Write-Host ('  FAIL  ' + $Name) }
}
function Assert-Eq($Actual, $Expected, [string]$Name) {
    $ok = ("$Actual" -eq "$Expected")
    Assert-True $ok ('{0} (actual={1}, expected={2})' -f $Name, $Actual, $Expected)
}
function Set-Snap([int]$CpuTemp = 45, [int]$GpuTemp = 45, [int]$FanMode = 0, [int]$PowerMode = 2,
                  [int]$CpuUtil = 20, [int]$GpuUtil = 15) {
    $script:Sync.Snapshot = [pscustomobject]@{
        CpuTemp = $CpuTemp; GpuTemp = $GpuTemp; CpuUtil = $CpuUtil; GpuUtil = $GpuUtil
        CpuFanRpm = 1200; GpuFanRpm = 0; PowerMode = $PowerMode; FanMode = $FanMode; CpuWatts = 35
        At = (Get-Date)
    }
}
function Clear-Slot { $script:Sync.Pending = $null }
function Get-Writes { return @($script:Test.Writes) }
function Reset-Writes { $script:Test.Writes = @(); $script:Test.Status = @(); $script:Test.Mini = 0 }

# ---- Mocks ---------------------------------------------------------------------
function Test-ReqSlotFree { return ($null -eq $script:Sync.Pending) }
function Request-Write {
    param([int]$Mode, [string]$Kind, [switch]$Startup)
    $script:Sync.Pending = [pscustomobject]@{ Mode = $Mode; Kind = $Kind; Startup = [bool]$Startup; At = (Get-Date) }
    $script:Test.Writes += ('{0}:{1}' -f $Kind, $Mode)
}
function Invoke-MiniNotify { param([string]$Title = '', [string]$Value = '', [string]$Text = '')
    $script:Test.Status += $(if ($Title) { $Title } else { $Text })
}
function Set-Status { param([string]$Text, [string]$Color = '') $script:Test.Status += $Text }
function Write-Dbg([string]$m) { $script:Test.Logs += $m }
function Save-Settings { $script:Test.SaveCount = [int]$script:Test.SaveCount + 1 }
function Show-MiniWindow { $script:Test.Mini++ }
function Get-CimInstance { param([string]$ClassName) return @() }   # 不查真实 WMI

# ---- 载入被测模块（与主程序相同的 dot-source 方式） -------------------------------
. (Join-Path $root 'panel-boost.ps1')
. (Join-Path $root 'panel-watcher.ps1')

Write-Host ''
Write-Host '=== 1. 默认状态 ==='
Assert-Eq $script:Settings.Watchers.Count 0 'Watchers 默认为空数组（不替用户启用规则）'
Assert-Eq $script:Settings.BoostWatchdogSec 15 'BoostWatchdogSec 默认 15'
Assert-Eq $script:Boost.Active $false 'Boost.Active 默认 false'

Write-Host ''
Write-Host '=== 2. 强冷开关 / 恢复 / 托盘小窗提示 ==='
Set-Snap -CpuTemp 60 -FanMode 0
Reset-Writes
Set-Boost -On $true
Assert-Eq $script:Boost.Active $true '强冷开启后 Active=true'
Assert-Eq $script:Boost.SavedFanMode 0 '强冷记录原 FanMode=0'
Assert-Eq ((Get-Writes) -join ',') 'fan:1' '强冷发 Request-Write -Mode 1 -Kind fan'
Assert-True (($script:Test.Status -join ',') -match '强冷 开') '强冷开启 托盘小窗提示'
Clear-Slot
Set-Snap -CpuTemp 60 -FanMode 1
Invoke-BoostTick
Assert-True ($null -ne $script:Boost.AckAt) 'EC 读回 FanMode=1 后看门狗确认'
Assert-Eq ((Get-Writes) -join ',') 'fan:1' '确认后不重复发请求'
Reset-Writes
Set-Boost -On $false
Assert-Eq $script:Boost.Active $false '强冷关闭后 Active=false'
Assert-Eq ((Get-Writes) -join ',') 'fan:0' '关闭强冷恢复原 FanMode=0'
Assert-True (($script:Test.Status -join ',') -match '强冷 关') '强冷关闭 托盘小窗提示'
Assert-Eq $script:Boost.SavedFanMode '' '恢复后 SavedFanMode 清空'
Clear-Slot

Write-Host ''
Write-Host '=== 3. 请求槽忙时不顶掉请求、下一轮补发 ==='
Reset-Writes
Set-Snap -FanMode 0
$script:Sync.Pending = [pscustomobject]@{ Mode = 2; Kind = 'power' }
Set-Boost -On $true
Assert-Eq ((Get-Writes) -join ',') '' '槽忙时 Set-Boost 不发请求'
Assert-Eq $script:Boost.PendingMode 1 '槽忙时记录待补发 Mode=1'
Clear-Slot
Invoke-BoostTick
Assert-Eq ((Get-Writes) -join ',') 'fan:1' '槽空闲后补发 Mode=1'
$script:Boost.PendingMode = $null

Write-Host ''
Write-Host '=== 4. 看门狗超时兜底（交回 EC 自动 0） ==='
$script:Settings.BoostWatchdogSec = 3
Set-Snap -FanMode 0
Set-Boost -On $true
Clear-Slot
$script:Boost.StartedAt = (Get-Date).AddSeconds(-10)   # 模拟 10s 未确认
Invoke-BoostTick
Assert-Eq $script:Boost.Active $false '超时后 Active=false'
Assert-Eq ((Get-Writes) -join ',') 'fan:1,fan:0' '超时强制 Request-Write -Mode 0 -Kind fan'
Assert-True (($script:Test.Status -join ',') -match '强冷超时') '超时提示 托盘小窗提示'
Assert-Eq $script:Boost.SavedFanMode '' '超时兜底后不保留旧模式'
Clear-Slot
$script:Settings.BoostWatchdogSec = 15

Write-Host ''
Write-Host '=== 5. 全局快捷键 Requested 切换 & Stop-Boost ==='
Reset-Writes
Set-Snap -FanMode 6
$script:Boost.Requested = $true
Invoke-BoostTick
Assert-Eq $script:Boost.Active $true 'Requested=true 触发强冷开'
Assert-Eq ((Get-Writes) -join ',') 'fan:1' '快捷键发 Mode=1'
Assert-Eq $script:Boost.SavedFanMode 6 '保存原自定义模式 6'
Clear-Slot
Stop-Boost
Assert-Eq $script:Boost.Active $false 'Stop-Boost 关闭强冷'
Assert-Eq ((Get-Writes) -join ',') 'fan:1,fan:6' 'Stop-Boost 恢复原 FanMode=6'
Assert-Eq $script:Boost.SavedFanMode '' 'Stop-Boost 后 SavedFanMode 清空'
Clear-Slot

Write-Host ''
Write-Host '=== 6. Watcher：all 规则触发 + 串行动作 + 冷却期 ==='
$script:Settings.Watchers = @()
Set-WatcherOverride -PowerOnAc $true
$ok = Add-WatcherRule -Id 'cool-down' -Match 'all' -CooldownSec 120 -Conditions @(
    @{ Type = 'telemetry'; Field = 'CpuTemp'; Op = 'ge'; Value = 90 },
    @{ Type = 'power'; Op = 'on_ac' }
) -Actions @(
    @{ Type = 'power'; Mode = 0 },
    @{ Type = 'fan'; Mode = 1 },
    @{ Type = 'notify'; Title = '温度保护'; Value = '已切安静+最大风扇' }
)
Assert-True $ok 'Add-WatcherRule 成功'
Assert-Eq $script:Settings.Watchers.Count 1 '规则数=1'
Reset-Writes
Set-Snap -CpuTemp 95 -FanMode 1 -PowerMode 2
Invoke-WatcherTick
Assert-Eq ((Get-Writes) -join ',') 'power:0' '第 1 轮只发 1 个硬件请求（power:0）'
Clear-Slot
Invoke-WatcherTick
Assert-Eq ((Get-Writes) -join ',') 'power:0,fan:1' '第 2 轮串行发 fan:1'
Clear-Slot
Invoke-WatcherTick
Assert-Eq ((Get-Writes) -join ',') 'power:0,fan:1' '第 3 轮不再发硬件请求'
Assert-True (($script:Test.Status -join ',') -match '温度保护') '托盘小窗提示 动作执行'
$summary = @(Get-WatcherSummary)
Assert-Eq $summary[0].LastMatched $true 'Get-WatcherSummary 记录最近触发'
Assert-True ($summary[0].CooldownRemainSec -gt 100) '冷却期剩余 >100s'
# 冷却期内重复触发不应发请求
Reset-Writes
Set-Snap -CpuTemp 96
Invoke-WatcherTick
Assert-Eq ((Get-Writes) -join ',') '' '冷却期内不重复触发'
Assert-True (@(Get-WatcherSummary -AsText).Count -ge 1) 'Get-WatcherSummary -AsText 输出正常'

Write-Host ''
Write-Host '=== 7. any/all 与 foreground/power 条件 ==='
Set-WatcherOverride -PowerOnAc $true -Foreground 'GameClient.exe'
$ruleAny = @{ Id = 'any-hot'; Enabled = $true; Match = 'any'; CooldownSec = 0; Conditions = @(
    @{ Type = 'telemetry'; Field = 'CpuTemp'; Op = 'ge'; Value = 98 },
    @{ Type = 'telemetry'; Field = 'GpuTemp'; Op = 'ge'; Value = 80 }
); Actions = @() }
$ruleAll = @{ Id = 'all-hot'; Enabled = $true; Match = 'all'; CooldownSec = 0; Conditions = $ruleAny.Conditions; Actions = @() }
$cold = [pscustomobject]@{ CpuTemp = 50; GpuTemp = 85 }
Assert-Eq (Test-WatcherRule $ruleAny $cold) $true 'any: 仅 GPU 达标即为 true'
Assert-Eq (Test-WatcherRule $ruleAll $cold) $false 'all: 仅 GPU 达标为 false'
$fgRule = @{ Id = 'fg'; Enabled = $true; Match = 'all'; Conditions = @(
    @{ Type = 'foreground'; Op = 'contains'; Value = 'gameclient' },
    @{ Type = 'power'; Op = 'on_ac' }
); Actions = @() }
Assert-Eq (Test-WatcherRule $fgRule $cold) $true 'foreground contains + power on_ac 命中'
Set-WatcherOverride -PowerOnAc $false -Foreground 'notepad.exe'
Assert-Eq (Test-WatcherRule $fgRule $cold) $false 'foreground 与 on_ac 均不命中'
Assert-True (Test-WatcherCondition @{ Type = 'power'; Op = 'on_dc' } $cold) 'power on_dc 命中'

Write-Host ''
Write-Host '=== 8. boost / miniwindow 动作 + 管理函数 ==='
$script:Settings.Watchers = @()
Set-Snap -FanMode 3
$ok2 = Add-WatcherRule -Id 'act-test' -CooldownSec 120 -Conditions @(
    @{ Type = 'telemetry'; Field = 'CpuUtil'; Op = 'gt'; Value = 90 }
) -Actions @(
    @{ Type = 'boost'; On = $true },
    @{ Type = 'miniwindow' }
)
Assert-True $ok2 '添加动作测试规则'
Reset-Writes
Set-Snap -CpuUtil 95 -FanMode 3
Invoke-WatcherTick
Assert-Eq $script:Boost.Active $true 'boost 动作调用 Set-Boost'
Assert-Eq ((Get-Writes) -join ',') 'fan:1' 'boost 动作经 Request-Write 发 fan:1'
Clear-Slot
Invoke-WatcherTick   # 下一轮排空队列中的 miniwindow 动作
Assert-True ($script:Test.Mini -ge 1) 'miniwindow 动作调用 Show-MiniWindow'
Assert-Eq ((Get-Writes) -join ',') 'fan:1' 'miniwindow 不占请求槽'
Clear-Slot
Assert-Eq (Set-WatcherEnabled 'act-test' $false) $true 'Set-WatcherEnabled 成功'
Assert-Eq $script:Settings.Watchers[0].Enabled $false '规则已禁用'
Assert-Eq (Remove-WatcherRule 'act-test') $true 'Remove-WatcherRule 成功'
Assert-Eq $script:Settings.Watchers.Count 0 '规则已删除'
Stop-Boost
Clear-Slot

Write-Host ''
Write-Host '=== 9. JSON 反序列化规则规整（PSCustomObject → Hashtable） ==='
$json = '[{"Id":"json-rule","Enabled":true,"Match":"any","Conditions":[{"Type":"telemetry","Field":"CpuTemp","Op":"ge","Value":90}],"Actions":[{"Type":"notify","Title":"告警","Value":"hot"}],"CooldownSec":60}]'
$script:Settings.Watchers = @($json | ConvertFrom-Json)
Initialize-WatcherState
Assert-True ($script:Settings.Watchers[0] -is [hashtable]) 'JSON 规则规整为 Hashtable'
Assert-Eq (Test-WatcherRule $script:Settings.Watchers[0] ([pscustomobject]@{ CpuTemp = 95 })) $true '规整后的规则可正常判定'
$script:Settings.Watchers = @()

Write-Host ''
Write-Host ('RESULT: {0} passed, {1} failed' -f $script:Test.Pass, $script:Test.Fail)
if ($script:Test.Fail -gt 0) { exit 1 }
exit 0



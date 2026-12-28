# panel-watcher.ps1 —— 声明式自动化规则（借鉴 OpenRevo Universal Watcher & Trigger Hub）
#
# 由 ClevoHelper.ps1 dot-source 载入，共享 $script: 作用域。规则存在
# $script:Settings.Watchers（数组，默认空数组；不替用户启用任何规则），由
# Invoke-WatcherTick 在每轮 Update-Panel 里评估，动作经 Request-Write 串行发出。
#
# 规则结构：
#   @{ Id='cool-down'; Enabled=$true; Match='all';      # 'all' | 'any'
#      Conditions=@(
#        @{ Type='telemetry'; Field='CpuTemp'; Op='ge'; Value=90 },
#        @{ Type='power'; Op='on_ac' },                 # 可选 AC/DC 边沿
#        @{ Type='foreground'; Op='contains'; Value='game' }
#      );
#      Actions=@(
#        @{ Type='power'; Mode=0 },                     # 0=Quiet 1=PowerSaving 2=Performance 3=Entertainment
#        @{ Type='fan';   Mode=1 },                     # 1=Max
#        @{ Type='osd';   Title='温度保护'; Value='已切安静+最大风扇' },
#        @{ Type='boost'; On=$true },                   # 调 Set-Boost
#        @{ Type='miniwindow' }                         # 调 Show-MiniWindow
#      );
#      CooldownSec=120 }
#
# 条件类型：telemetry（快照字段，ge/le/gt/lt/eq/ne）、power（on_ac/on_dc，
# Win32_Battery 缓存 30s）、foreground（contains/eq/not_contains，
# GetForegroundWindow + GetWindowThreadProcessId + Get-Process，缓存 2s）。
# 动作类型：power、fan、osd、boost、miniwindow。
#
# 写硬件只走 Request-Write，且一次只发一个请求，避免顶掉同一个 $script:Sync.Pending 槽。

if ($null -eq $script:Settings) { $script:Settings = @{} }
if ($null -eq $script:Settings.Watchers) { $script:Settings.Watchers = @() }

$script:WatcherState = @{
    LastFired         = @{}                                      # ruleId -> DateTime
    LastResult        = @{}                                      # ruleId -> 最近一次评估详情
    PowerOnAc         = $null                                    # WMI 电源状态缓存
    PowerAt           = [datetime]::MinValue
    FgName            = ''                                       # 前台进程名缓存
    FgAt              = [datetime]::MinValue
    ActionQueue       = New-Object System.Collections.ArrayList  # 串行动作队列
    PowerOverride     = $null                                    # 测试注入：AC/DC
    ForegroundOverride = $null                                   # 测试注入：前台进程名
}

if (-not ('ClevoHelper.WatcherWin32' -as [type])) {
    Add-Type -Namespace ClevoHelper -Name WatcherWin32 -MemberDefinition @'
[DllImport("user32.dll")]
public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")]
public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
'@
}

# ConvertFrom-Json 读回来的是 PSCustomObject，这里统一规整成 Hashtable
# （PowerShell 5.1 没有 ConvertFrom-Json -AsHashtable，必须自己递归）。
function Convert-WatcherObjectToHashtable($o) {
    if ($null -eq $o) { return $null }
    if ($o -is [System.Collections.IDictionary]) {
        $h = @{}
        foreach ($k in $o.Keys) { $h[[string]$k] = Convert-WatcherObjectToHashtable $o[$k] }
        return $h
    }
    if ($o -is [System.Collections.IEnumerable] -and -not ($o -is [string])) {
        $list = New-Object System.Collections.ArrayList
        foreach ($item in $o) { [void]$list.Add((Convert-WatcherObjectToHashtable $item)) }
        return $list.ToArray()
    }
    # ConvertFrom-Json（PS 5.1）产出的是 PSCustomObject；只转换这一种复合对象，
    # 绝不能按 PSObject.Properties 判断，否则字符串/数字也会被当成对象拆成哈希表。
    if ($o -is [System.Management.Automation.PSCustomObject]) {
        $h = @{}
        foreach ($p in $o.PSObject.Properties) { $h[$p.Name] = Convert-WatcherObjectToHashtable $p.Value }
        return $h
    }
    return $o
}

function Initialize-WatcherState {
    if ($null -eq $script:Settings) { $script:Settings = @{} }
    if ($null -eq $script:Settings.Watchers) { $script:Settings.Watchers = @() }
    if (-not $script:WatcherState) {
        $script:WatcherState = @{
            LastFired = @{}; LastResult = @{}; PowerOnAc = $null; PowerAt = [datetime]::MinValue
            FgName = ''; FgAt = [datetime]::MinValue
            ActionQueue = New-Object System.Collections.ArrayList
            PowerOverride = $null; ForegroundOverride = $null
        }
    }
    $norm = New-Object System.Collections.ArrayList
    $i = 0
    foreach ($raw in @($script:Settings.Watchers)) {
        if ($null -eq $raw) { continue }
        $h = Convert-WatcherObjectToHashtable $raw
        if (-not ($h -is [System.Collections.IDictionary])) { continue }
        if (-not $h.ContainsKey('Id') -or -not $h['Id']) { $h['Id'] = 'rule-' + $i }
        $i++
        [void]$norm.Add($h)
    }
    $script:Settings.Watchers = $norm.ToArray()
}

# 测试注入口：只对诊断脚本开放，正常运行时保持 $null
function Set-WatcherOverride($PowerOnAc = $null, [string]$Foreground = $null) {
    Initialize-WatcherState
    $script:WatcherState.PowerOverride = $PowerOnAc
    $script:WatcherState.ForegroundOverride = if ($Foreground -eq '') { $null } else { $Foreground }
    $script:WatcherState.PowerAt = [datetime]::MinValue
    $script:WatcherState.FgAt = [datetime]::MinValue
}

# 若主程序提供了 Invoke-V3Osd（panel-boost.ps1）就复用，否则直接适配 Show-Osd
function Invoke-WatcherOsd([string]$Title, [string]$Text = '') {
    if (Get-Command Invoke-V3Osd -ErrorAction SilentlyContinue) {
        return [void](Invoke-V3Osd -Title $Title -Text $Text)
    }
    $cmd = Get-Command Show-Osd -ErrorAction SilentlyContinue
    if (-not $cmd) { return }
    try {
        $p = $cmd.Parameters
        $body = if ($Text) { $Text } else { $Title }
        if ($p.ContainsKey('Title') -and $p.ContainsKey('Value')) { Show-Osd -Title $Title -Value $body }
        elseif ($p.ContainsKey('Title') -and $p.ContainsKey('Text')) { Show-Osd -Title $Title -Text $body }
        elseif ($p.ContainsKey('Title')) { Show-Osd -Title $Title }
        elseif ($p.ContainsKey('Text')) { Show-Osd -Text $body }
        elseif ($p.ContainsKey('Message')) { Show-Osd -Message $body }
        else { Show-Osd $body }
    }
    catch { Write-Dbg ('WATCHER/OSD failed: ' + $_.Exception.Message) }
}

# Win32_Battery.BatteryStatus: 1=Discharging 2=AC 3=Fully Charged 4=Low 5=Critical
# 6..9=Charging 10=Undefined 11=Partially Charged。缓存 30s，避免每 400ms 查 WMI。
function Get-WatcherPowerState([switch]$Force) {
    Initialize-WatcherState
    $st = $script:WatcherState
    $now = Get-Date
    if (-not $Force -and $null -ne $st.PowerOnAc -and ($now - $st.PowerAt).TotalSeconds -lt 30) {
        return [bool]$st.PowerOnAc
    }
    if ($null -ne $st.PowerOverride) {
        $st.PowerOnAc = [bool]$st.PowerOverride
        $st.PowerAt = $now
        return [bool]$st.PowerOnAc
    }
    $onAc = $null
    try {
        $bat = @(Get-CimInstance Win32_Battery -ErrorAction Stop)
        # 台式机没有电池对象 → 视为插电
        if ($bat.Count -eq 0) { $onAc = $true }
        else {
            $anyDc = $false
            foreach ($b in $bat) {
                $code = [int]$b.BatteryStatus
                if ($code -in @(1, 4, 5)) { $anyDc = $true; break }
            }
            $onAc = -not $anyDc
        }
    }
    catch {
        try {
            $bat = @(Get-WmiObject Win32_Battery -ErrorAction Stop)
            $anyDc = $false
            foreach ($b in $bat) {
                $code = [int]$b.BatteryStatus
                if ($code -in @(1, 4, 5)) { $anyDc = $true; break }
            }
            $onAc = ($bat.Count -eq 0) -or (-not $anyDc)
        }
        catch { $onAc = $null }
    }
    if ($null -eq $onAc) {
        # 读不到电源信息时不臆断：沿用旧缓存，首次则保守按非 AC 处理
        if ($null -ne $st.PowerOnAc) { return [bool]$st.PowerOnAc }
        $onAc = $false
    }
    $st.PowerOnAc = [bool]$onAc
    $st.PowerAt = $now
    return [bool]$onAc
}

# 前台进程名，缓存 2s（GetForegroundWindow + GetWindowThreadProcessId + Get-Process）
function Get-WatcherForegroundName([switch]$Force) {
    Initialize-WatcherState
    $st = $script:WatcherState
    $now = Get-Date
    if (-not $Force -and $null -ne $st.FgAt -and ($now - $st.FgAt).TotalSeconds -lt 2) {
        return [string]$st.FgName
    }
    if ($null -ne $st.ForegroundOverride) {
        $st.FgName = [string]$st.ForegroundOverride
        $st.FgAt = $now
        return $st.FgName
    }
    $name = ''
    try {
        $hwnd = [ClevoHelper.WatcherWin32]::GetForegroundWindow()
        if ($hwnd -ne [IntPtr]::Zero) {
            $procId = [uint32]0
            [void][ClevoHelper.WatcherWin32]::GetWindowThreadProcessId($hwnd, [ref]$procId)
            if ($procId -gt 0) {
                $p = Get-Process -Id ([int]$procId) -ErrorAction SilentlyContinue
                if ($p) { $name = [string]$p.ProcessName }
            }
        }
    }
    catch { Write-Dbg ('WATCHER: foreground probe failed: ' + $_.Exception.Message) }
    $st.FgName = $name
    $st.FgAt = $now
    return $name
}

function Test-WatcherCondition($Condition, $Snapshot) {
    if ($null -eq $Condition) { return $false }
    $type = ([string]$Condition.Type).ToLowerInvariant()
    switch -Exact ($type) {
        'telemetry' {
            $field = [string]$Condition.Field
            if (-not $field -or $null -eq $Snapshot) { return $false }
            $prop = $Snapshot.PSObject.Properties[$field]
            if ($null -eq $prop -or $null -eq $prop.Value) { return $false }
            $lv = 0.0; $rv = 0.0
            try { $lv = [double]$prop.Value; $rv = [double]$Condition.Value }
            catch { return $false }
            $op = ([string]$Condition.Op).ToLowerInvariant()
            switch -Exact ($op) {
                'ge' { return ($lv -ge $rv) }
                'le' { return ($lv -le $rv) }
                'gt' { return ($lv -gt $rv) }
                'lt' { return ($lv -lt $rv) }
                'eq' { return ([Math]::Abs($lv - $rv) -lt 0.000001) }
                'ne' { return ([Math]::Abs($lv - $rv) -ge 0.000001) }
                '>=' { return ($lv -ge $rv) }
                '<=' { return ($lv -le $rv) }
                '>'  { return ($lv -gt $rv) }
                '<'  { return ($lv -lt $rv) }
                default { Write-Dbg ('WATCHER: 未知 telemetry 运算符 ' + $op); return $false }
            }
        }
        'power' {
            $op = ([string]$Condition.Op).ToLowerInvariant()
            if ($op -eq 'on_ac') { return (Get-WatcherPowerState) }
            if ($op -eq 'on_dc') { return (-not (Get-WatcherPowerState)) }
            Write-Dbg ('WATCHER: 未知 power 运算符 ' + $op)
            return $false
        }
        'foreground' {
            $op = ([string]$Condition.Op).ToLowerInvariant()
            $want = [string]$Condition.Value
            if (-not $want) { return $false }
            $fg = Get-WatcherForegroundName
            switch -Exact ($op) {
                'contains'     { return ($fg.IndexOf($want, [StringComparison]::OrdinalIgnoreCase) -ge 0) }
                'not_contains' { return ($fg.IndexOf($want, [StringComparison]::OrdinalIgnoreCase) -lt 0) }
                'eq'           { return ($fg.Equals($want, [StringComparison]::OrdinalIgnoreCase)) }
                default        { Write-Dbg ('WATCHER: 未知 foreground 运算符 ' + $op); return $false }
            }
        }
        default { Write-Dbg ('WATCHER: 未知条件类型 ' + $type); return $false }
    }
    return $false
}

# 纯条件判定（不含冷却）：供自检与 UI 预览
function Test-WatcherRule($Rule, $Snapshot = $null) {
    if ($null -eq $Rule) { return $false }
    if ($null -eq $Snapshot) { $Snapshot = $script:Sync.Snapshot }
    $ev = Get-WatcherEvaluation -Rule $Rule -Snapshot $Snapshot
    return [bool]$ev.Matched
}

# 返回详细评估：@{ Matched; Match; Reasons }
function Get-WatcherEvaluation($Rule, $Snapshot = $null) {
    if ($null -eq $Rule) { return @{ Matched = $false; Match = 'all'; Reasons = @('规则为空') } }
    if ($null -eq $Snapshot) { $Snapshot = $script:Sync.Snapshot }
    $conds = @($Rule.Conditions)
    if ($conds.Count -eq 0) { return @{ Matched = $false; Match = 'all'; Reasons = @('无条件，不触发') } }
    $matchMode = if ($Rule.ContainsKey('Match') -and $Rule.Match) { ([string]$Rule.Match).ToLowerInvariant() } else { 'all' }
    if ($matchMode -ne 'any') { $matchMode = 'all' }
    $matched = ($matchMode -eq 'all')
    $reasons = New-Object System.Collections.ArrayList
    foreach ($c in $conds) {
        $ok = Test-WatcherCondition -Condition $c -Snapshot $Snapshot
        $label = if ($c.ContainsKey('Field')) { '{0}.{1}' -f $c.Type, $c.Field } else { [string]$c.Type }
        [void]$reasons.Add(('{0} {1} {2} => {3}' -f $label, $c.Op, $c.Value, $(if ($ok) { 'true' } else { 'false' })))
        if ($matchMode -eq 'any') { if ($ok) { $matched = $true } }
        else { if (-not $ok) { $matched = $false } }
    }
    return @{ Matched = $matched; Match = $matchMode; Reasons = $reasons.ToArray() }
}

function Get-WatcherCooldown($Rule) {
    $cd = 120
    if ($null -ne $Rule -and $Rule.ContainsKey('CooldownSec') -and $null -ne $Rule.CooldownSec) {
        try { $cd = [int]$Rule.CooldownSec } catch { $cd = 120 }
    }
    return [Math]::Max(0, $cd)
}

# 执行单条动作；硬件动作返回 $false 表示请求槽忙、本轮未发（留给下轮重试）
function Invoke-WatcherAction($Action) {
    if ($null -eq $Action) { return $true }
    $type = ([string]$Action.Type).ToLowerInvariant()
    switch -Exact ($type) {
        'power' {
            if (-not (Test-ReqSlotFree)) { return $false }
            Request-Write -Mode ([int]$Action.Mode) -Kind 'power'
            Write-Dbg ('WATCHER: action power → Request-Write -Mode {0}' -f [int]$Action.Mode)
            return $true
        }
        'fan' {
            if (-not (Test-ReqSlotFree)) { return $false }
            Request-Write -Mode ([int]$Action.Mode) -Kind 'fan'
            Write-Dbg ('WATCHER: action fan → Request-Write -Mode {0}' -f [int]$Action.Mode)
            return $true
        }
        'osd' {
            $title = if ($Action.ContainsKey('Title')) { [string]$Action.Title } else { '自动化' }
            $val = if ($Action.ContainsKey('Value')) { [string]$Action.Value } else { '' }
            Invoke-WatcherOsd -Title $title -Text $val
            return $true
        }
        'boost' {
            if (-not (Get-Command Set-Boost -ErrorAction SilentlyContinue)) {
                Write-Dbg 'WATCHER: Set-Boost 不可用，跳过 boost 动作'
                return $true
            }
            $on = $true
            if ($Action.ContainsKey('On') -and $null -ne $Action.On) { $on = [bool]$Action.On }
            elseif ($Action.ContainsKey('Mode')) { $on = ([int]$Action.Mode -ne 0) }
            Set-Boost -On $on
            Write-Dbg ('WATCHER: action boost → Set-Boost -On {0}' -f $on)
            return $true
        }
        'miniwindow' {
            if (-not (Get-Command Show-MiniWindow -ErrorAction SilentlyContinue)) {
                Write-Dbg 'WATCHER: Show-MiniWindow 不可用，跳过 miniwindow 动作'
                return $true
            }
            Show-MiniWindow
            Write-Dbg 'WATCHER: action miniwindow → Show-MiniWindow'
            return $true
        }
        default { Write-Dbg ('WATCHER: 未知动作类型 ' + $type); return $true }
    }
}

# 每轮 Update-Panel 调用：推进串行动作队列，再评估规则（一次 tick 最多触发一条）
function Invoke-WatcherTick($Snapshot = $null) {
    Initialize-WatcherState
    if ($null -eq $Snapshot) { $Snapshot = $script:Sync.Snapshot }
    $q = $script:WatcherState.ActionQueue
    $guard = 0

    # 先排空上一轮排入的动作：硬件动作一次只发一个，槽忙就原地等
    while ($q.Count -gt 0 -and $guard -lt 32) {
        $guard++
        $item = $q[0]
        $a = $item.Action
        $type = ([string]$a.Type).ToLowerInvariant()
        $isHw = ($type -eq 'power' -or $type -eq 'fan')
        if ($isHw) {
            if (-not (Test-ReqSlotFree)) { return }
            $ok = Invoke-WatcherAction -Action $a
            if ($ok) { [void]$q.RemoveAt(0) }
            return   # 一轮只发一个硬件请求；余下动作下一轮继续
        }
        [void](Invoke-WatcherAction -Action $a)
        [void]$q.RemoveAt(0)
    }
    if ($q.Count -gt 0) { return }

    $now = Get-Date
    foreach ($r in @($script:Settings.Watchers)) {
        if (-not [bool]$r.Enabled) { continue }
        $id = [string]$r.Id
        $cd = Get-WatcherCooldown $r
        $last = $null
        if ($script:WatcherState.LastFired.ContainsKey($id)) { $last = $script:WatcherState.LastFired[$id] }
        if ($null -ne $last -and ($now - $last).TotalSeconds -lt $cd) { continue }

        $ev = Get-WatcherEvaluation -Rule $r -Snapshot $Snapshot
        if (-not $ev.Matched) { continue }

        $script:WatcherState.LastFired[$id] = $now
        $script:WatcherState.LastResult[$id] = $ev
        Write-Dbg ('WATCHER: 触发 [{0}] match={1} cd={2}s reasons={3}' -f $id, $ev.Match, $cd, ($ev.Reasons -join '; '))
        foreach ($a in @($r.Actions)) {
            if ($null -eq $a) { continue }
            $ah = Convert-WatcherObjectToHashtable $a
            if ($ah) { [void]$q.Add(@{ RuleId = $id; Action = $ah }) }
        }
        # 本轮先推进一步：osd 等立即执行；第一个硬件动作只在槽空闲时发出
        if ($q.Count -gt 0) {
            $a = $q[0].Action
            $type = ([string]$a.Type).ToLowerInvariant()
            $isHw = ($type -eq 'power' -or $type -eq 'fan')
            if (-not $isHw -or (Test-ReqSlotFree)) {
                if (Invoke-WatcherAction -Action $a) { [void]$q.RemoveAt(0) }
            }
        }
        break   # 本轮到此为止，下轮再排空队列 / 评估其它规则
    }
}

# 自检与 UI 用的规则摘要；-AsText 返回可直接显示的字符串数组
function Get-WatcherSummary([switch]$AsText) {
    Initialize-WatcherState
    $now = Get-Date
    $out = New-Object System.Collections.ArrayList
    foreach ($r in @($script:Settings.Watchers)) {
        $id = [string]$r.Id
        $cd = Get-WatcherCooldown $r
        $last = $null
        if ($script:WatcherState.LastFired.ContainsKey($id)) { $last = $script:WatcherState.LastFired[$id] }
        $remain = 0
        if ($null -ne $last) { $remain = [int][Math]::Max(0, [Math]::Ceiling($cd - ($now - $last).TotalSeconds)) }
        $ev = $null
        if ($script:WatcherState.LastResult.ContainsKey($id)) { $ev = $script:WatcherState.LastResult[$id] }
        [void]$out.Add(@{
            Id                = $id
            Enabled           = [bool]$r.Enabled
            Match             = $(if ($r.ContainsKey('Match') -and $r.Match) { [string]$r.Match } else { 'all' })
            ConditionsCount   = @($r.Conditions).Count
            ActionsCount      = @($r.Actions).Count
            CooldownSec       = $cd
            LastFired         = $last
            CooldownRemainSec = $remain
            LastMatched       = $(if ($null -ne $ev) { [bool]$ev.Matched } else { $null })
            LastReasons       = $(if ($null -ne $ev) { @($ev.Reasons) } else { @() })
        })
    }
    if ($AsText) {
        if ($out.Count -eq 0) { return @('（无自动化规则）') }
        return @($out | ForEach-Object {
            '[{0}] {1} match={2} cond={3} act={4} cd={5}s remain={6}s last={7}' -f
                $_.Id, $(if ($_.Enabled) { 'ON' } else { 'OFF' }), $_.Match,
                $_.ConditionsCount, $_.ActionsCount, $_.CooldownSec, $_.CooldownRemainSec,
                $(if ($null -eq $_.LastFired) { 'never' } else { $_.LastFired.ToString('HH:mm:ss') })
        })
    }
    return $out.ToArray()
}

# ---- 后续 UI 管理入口 ----------------------------------------------------------
function Add-WatcherRule {
    param(
        [Parameter(Mandatory = $true)][string]$Id,
        $Conditions = @(),
        $Actions = @(),
        [ValidateSet('all', 'any')][string]$Match = 'all',
        [int]$CooldownSec = 120,
        [bool]$Enabled = $true
    )
    Initialize-WatcherState
    foreach ($r in @($script:Settings.Watchers)) {
        if ([string]$r.Id -eq $Id) { Write-Dbg ('WATCHER: 规则已存在 ' + $Id); return $false }
    }
    $condList = Convert-WatcherObjectToHashtable $Conditions
    $actList = Convert-WatcherObjectToHashtable $Actions
    $rule = @{
        Id = $Id; Enabled = $Enabled; Match = $Match
        Conditions = @($condList); Actions = @($actList)
        CooldownSec = [Math]::Max(0, $CooldownSec)
    }
    $list = New-Object System.Collections.ArrayList
    foreach ($r in @($script:Settings.Watchers)) { [void]$list.Add($r) }
    [void]$list.Add($rule)
    $script:Settings.Watchers = $list.ToArray()
    Save-Settings
    Write-Dbg ('WATCHER: 新增规则 [{0}] enabled={1} match={2} cd={3}s' -f $Id, $Enabled, $Match, $rule.CooldownSec)
    return $true
}

function Remove-WatcherRule([string]$Id) {
    Initialize-WatcherState
    $list = New-Object System.Collections.ArrayList
    $found = $false
    foreach ($r in @($script:Settings.Watchers)) {
        if ([string]$r.Id -eq $Id) { $found = $true }
        else { [void]$list.Add($r) }
    }
    if (-not $found) { return $false }
    $script:Settings.Watchers = $list.ToArray()
    $script:WatcherState.LastFired.Remove($Id)
    $script:WatcherState.LastResult.Remove($Id)
    for ($i = $script:WatcherState.ActionQueue.Count - 1; $i -ge 0; $i--) {
        if ([string]$script:WatcherState.ActionQueue[$i].RuleId -eq $Id) {
            [void]$script:WatcherState.ActionQueue.RemoveAt($i)
        }
    }
    Save-Settings
    Write-Dbg ('WATCHER: 删除规则 [{0}]' -f $Id)
    return $true
}

function Set-WatcherEnabled([string]$Id, [bool]$Enabled) {
    Initialize-WatcherState
    $found = $false
    foreach ($r in @($script:Settings.Watchers)) {
        if ([string]$r.Id -eq $Id) { $r.Enabled = $Enabled; $found = $true; break }
    }
    if (-not $found) { return $false }
    if (-not $Enabled) {
        for ($i = $script:WatcherState.ActionQueue.Count - 1; $i -ge 0; $i--) {
            if ([string]$script:WatcherState.ActionQueue[$i].RuleId -eq $Id) {
                [void]$script:WatcherState.ActionQueue.RemoveAt($i)
            }
        }
    }
    Save-Settings
    Write-Dbg ('WATCHER: 规则 [{0}] 启用 → {1}' -f $Id, $Enabled)
    return $true
}

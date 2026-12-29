# patch-r15d-battperf.ps1 — 电池页每帧 51~73ms 的元凶：paint 里每帧 Get-WmiObject Win32_Battery
$ErrorActionPreference = 'Stop'
$src = 'C:\Users\yeguang\DSH\ClevoHelper\src'
$ui = Join-Path $src 'ClevoHelper.ps1'
$paint = Join-Path $src 'panel-paint.ps1'

function Get-Text([string]$p) { [System.IO.File]::ReadAllText($p).Replace("`r`n", "`n") }
function Set-Text([string]$p, [string]$t) { [System.IO.File]::WriteAllText($p, $t, (New-Object System.Text.UTF8Encoding($true))) }
foreach ($f in @($ui, $paint)) { if (-not (Test-Path ($f + '.bak-r15d'))) { Copy-Item $f ($f + '.bak-r15d') -Force } }

# 1) paint：60 秒缓存
$t = Get-Text $paint
$old = @'
            # 预计可用：Win32_Battery.EstimatedRunTime 单位分钟；接电源时是 71582788（无效值）→ 显示"接电源"。
            $runMin = 0
            try {
                $wb = Get-WmiObject -Class Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1
                if ($wb -and $wb.EstimatedRunTime -and [int]$wb.EstimatedRunTime -lt 100000) { $runMin = [int]$wb.EstimatedRunTime }
            } catch { }
'@ -replace "`r`n", "`n"
$new = @'
            # 预计可用：Win32_Battery.EstimatedRunTime 单位分钟；接电源时是 71582788（无效值）→ 显示"接电源"。
            # **60 秒缓存**：这里每帧重画都会走到。直接查 WMI 会让电池页每帧多花 50~70ms
            # （日志里整串 "PAINT-SLOW 51~73ms 标签页 batt" 就是它），而这个值本身一分钟才变一次。
            if ($null -eq $script:BattRunMinT -or ((Get-Date) - $script:BattRunMinT).TotalSeconds -ge 60) {
                $script:BattRunMin = 0
                try {
                    $wb = Get-WmiObject -Class Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1
                    if ($wb -and $wb.EstimatedRunTime -and [int]$wb.EstimatedRunTime -lt 100000) { $script:BattRunMin = [int]$wb.EstimatedRunTime }
                } catch { }
                $script:BattRunMinT = Get-Date
            }
            $runMin = [int]$script:BattRunMin
'@ -replace "`r`n", "`n"
if (-not $t.Contains($old)) { throw 'paint: 没找到 预计可用 段' }
$t = $t.Replace($old, $new)
Set-Text $paint $t
Write-Host '[1/2] panel-paint.ps1  Win32_Battery 改 60 秒缓存'

# 2) ui：初始化两个变量（避免严格模式下引用未定义变量）
$t = Get-Text $ui
$anchor = '$script:BattHistory = Get-BatteryHistory   # 满充容量历史（7 天缓存，来自 powercfg 报告）'
$i = $t.IndexOf($anchor)
if ($i -lt 0) { throw 'ui: 没找到 BattHistory 初始化行' }
$iEnd = $t.IndexOf("`n", $i)
$add = "`n" + '$script:BattRunMin = 0; $script:BattRunMinT = $null   # 「预计可用」的 60 秒缓存（见 panel-paint.ps1）'
$t = $t.Insert($iEnd, $add)
Set-Text $ui $t
Write-Host '[2/2] ClevoHelper.ps1  初始化 BattRunMin / BattRunMinT'

Write-Host '--- 语法检查 ---'
foreach ($f in @('ClevoHelper.ps1', 'panel-paint.ps1')) {
    $errs = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile((Join-Path $src $f), [ref]$null, [ref]$errs)
    '{0,-20} 错误 {1}' -f $f, ($errs | Measure-Object).Count
    if ($errs) { $errs | Select-Object -First 3 | ForEach-Object { '   ' + $_.Message } }
}
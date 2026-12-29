# patch-r14-battery.ps1 — 电池页三处缺陷 + 两处措辞
# 教训：函数名不能叫 RD/RW —— rd 是 Remove-Item 的内置别名，别名优先级高于函数，
#       上一版脚本因此把 src\misc.ps1 删掉了（已从 .bak-r14 复原，git diff 为空）。
$ErrorActionPreference = 'Stop'
$src = 'C:\Users\yeguang\DSH\ClevoHelper\src'
$misc = Join-Path $src 'misc.ps1'
$paint = Join-Path $src 'panel-paint.ps1'
$ui = Join-Path $src 'ClevoHelper.ps1'

function Get-Text([string]$p) { [System.IO.File]::ReadAllText($p).Replace("`r`n", "`n") }
function Set-Text([string]$p, [string]$t) {
    [System.IO.File]::WriteAllText($p, $t, (New-Object System.Text.UTF8Encoding($true)))
}

foreach ($f in @($misc, $paint, $ui)) {
    if (-not (Test-Path ($f + '.bak-r14'))) { Copy-Item $f ($f + '.bak-r14') -Force }
}

# ---------------- 1) misc.ps1：厂商属性名写错 + 化学显示裸整数 ----------------
$t = Get-Text $misc
$before = $t
$t = $t.Replace('$sd.Manufacturer', '$sd.ManufactureName')
if ($t -eq $before) { throw 'misc.ps1: 没找到 $sd.Manufacturer' }

$oldChem = 'try { if ($sd.Chemistry) { $r.Chem = [string]$sd.Chemistry.Trim() } } catch { }'
if (-not $t.Contains($oldChem)) { throw 'misc.ps1: 没找到 Chemistry 行' }
$newChem = @'
try {
                        # Chemistry 是 SmartBattery 规范：4 个 ASCII 字符按小端塞进一个 DWORD。
                        # 本机实测 0x4E4F494C → 字节 4C 49 4F 4E → "LION"（锂离子）。
                        # 以前直接 ToString() 把 1313818956 丢到界面上，用户看到的是个无意义大数。
                        if ($sd.Chemistry) {
                            $cb = [BitConverter]::GetBytes([uint32]$sd.Chemistry)
                            $cs = -join ($cb | ForEach-Object { [char]$_ })
                            if ($cs -eq 'LION') { $r.Chem = '锂离子 LION' }
                            elseif ($cs -eq 'LIP') { $r.Chem = '锂聚合物 LIP' }
                            elseif ($cs -match '^[\x20-\x7E]{4}$') { $r.Chem = $cs }
                        }
                    } catch { }
'@ -replace "`r`n", "`n"
$t = $t.Replace($oldChem, $newChem.TrimEnd("`n"))
Set-Text $misc $t
Write-Host '[1/3] misc.ps1  厂商→ManufactureName；化学→LION 解码'

# ---------------- 2) panel-paint.ps1：制造→损耗 / 续航措辞 / 功率正负语义 ----------------
$t = Get-Text $paint
$L = $t -split "`n"

$iC = -1; $jC = -1
for ($i = 0; $i -lt $L.Count; $i++) {
    if ($iC -lt 0 -and $L[$i] -match '^\s*#\s*ManufactureDate 是 WMI 原始串') { $iC = $i }
    if ($L[$i] -match '^\s*\$n\.BhCycles\.Text = \$madeDisp') { $jC = $i; break }
}
if ($iC -lt 0 -or $jC -lt 0 -or ($jC - $iC) -gt 8) { throw "paint: 制造日期块定位失败 iC=$iC jC=$jC" }
$indent = ([regex]::Match($L[$jC], '^\s*')).Value
$newC = @(
    ($indent + '# 这台机器的 ManufactureDate 被 BIOS 遮蔽（实测返回 **************.**********），')
    ($indent + '# 循环次数又恒为 0，所以这一格改显示「损耗」= 100 - 健康度：两个数都是实测的。')
    ($indent + '$n.BhCycles.Text = $(if ($bh.Health) { ''{0:N1}%'' -f (100.0 - [double]$bh.Health) } else { ''—'' })')
)
$L = @($L[0..($iC - 1)]) + $newC + @($L[($jC + 1)..($L.Count - 1)])
$t = ($L -join "`n")

$oldLeft = ($t -split "`n" | Where-Object { $_ -match '^\s*\$n\.BhLeft\.Text = ' } | Select-Object -First 1)
if (-not $oldLeft) { throw 'paint: 没找到 BhLeft 行' }
$indL = ([regex]::Match($oldLeft, '^\s*')).Value
$newLeft = $indL + '$n.BhLeft.Text = $(if ($runMin -gt 0) { $(if ($runMin -ge 60) { ''{0} 小时 {1} 分'' -f [int]($runMin / 60), ($runMin % 60) } else { ''{0} 分钟'' -f $runMin }) } else { ''接电源'' })'
$t = $t.Replace($oldLeft, $newLeft)

$oldRate = ($t -split "`n" | Where-Object { $_ -match '^\s*\$n\.BhRate\.Text = ' } | Select-Object -First 1)
if (-not $oldRate) { throw 'paint: 没找到 BhRate 行' }
$indR = ([regex]::Match($oldRate, '^\s*')).Value
$newRate = @(
    ($indR + '# 放电写成「放电 48.8 W」而不写「-48.8 W」：负号在界面上会被读成"是不是接反了"。')
    ($indR + 'if ($null -ne $bh.ChargeMw -or $null -ne $bh.DischargeMw) {')
    ($indR + '    $n.BhRate.Text = $(if ($rateMw -gt 0) { ''充电 {0:N1} W'' -f ($rateMw / 1000.0) }')
    ($indR + '                      elseif ($rateMw -lt 0) { ''放电 {0:N1} W'' -f ([Math]::Abs($rateMw) / 1000.0) }')
    ($indR + '                      else { ''0.0 W'' })')
    ($indR + '}')
    ($indR + 'else { $n.BhRate.Text = ''—'' }')
) -join "`n"
$t = $t.Replace($oldRate, $newRate)
Set-Text $paint $t
Write-Host '[2/3] panel-paint.ps1  制造→损耗；27 分钟；放电 xx W'

# ---------------- 3) ClevoHelper.ps1：那一格的标签也得跟着改 ----------------
$t = Get-Text $ui
$n = ([regex]::Matches($t, 'Text="制造 "')).Count
if ($n -ne 1) { throw "ui: Text=`"制造 `" 命中 $n 次（应为 1）" }
$t = $t.Replace('Text="制造 "', 'Text="损耗 "')
Set-Text $ui $t
Write-Host '[3/3] ClevoHelper.ps1  标签 制造 → 损耗'

Write-Host ''
Write-Host '--- 语法检查 ---'
foreach ($f in @('ClevoHelper.ps1', 'panel-paint.ps1', 'misc.ps1', 'panel-core.ps1')) {
    $p = Join-Path $src $f
    $errs = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile($p, [ref]$null, [ref]$errs)
    '{0,-20} 错误 {1}' -f $f, ($errs | Measure-Object).Count
    if ($errs) { $errs | Select-Object -First 3 | ForEach-Object { '   ' + $_.Message } }
}

# patch-r16-idle.ps1 — 采样器降频：窗口收进托盘后从 250ms 放慢到 1500ms
# 依据：A/B 实测（_probe\ab-paint-cpu.ps1）静置单核占用 19.77%，其中重画只占 3.13pp，
#      大头是采样循环里的 WMI / Get-Counter / NVML / DCHU 读。窗口藏着时没人看这些数字。
$ErrorActionPreference = 'Stop'
$src = 'C:\Users\yeguang\DSH\ClevoHelper\src'
$ui = Join-Path $src 'ClevoHelper.ps1'

function Get-Text([string]$p) { [System.IO.File]::ReadAllText($p).Replace("`r`n", "`n") }
function Set-Text([string]$p, [string]$t) { [System.IO.File]::WriteAllText($p, $t, (New-Object System.Text.UTF8Encoding($true))) }
if (-not (Test-Path ($ui + '.bak-r16'))) { Copy-Item $ui ($ui + '.bak-r16') -Force }

$t = Get-Text $ui

# 1) Sync 表加 PanelVisible（初值按"启动是否直接进托盘"）
$anchor = '$script:Sync.BrightWrote = $false  # 用户/场景写过亮度后就别再补记基线（见采样器里的"亮度基线补记"）'
$i = $t.IndexOf($anchor)
if ($i -lt 0) { throw '没找到 BrightWrote 行' }
$iEnd = $t.IndexOf("`n", $i)
$ins = @'

# 采样器降频用：窗口可见=用户在看，250ms 一采；收进托盘=没人看，1500ms 一采。
# 初值按"启动直接进托盘"判断；之后由 IsVisibleChanged 事件维护（见下面的挂接）。
$script:Sync.PanelVisible = -not [bool]$script:Settings.StartToTray
'@ -replace "`r`n", "`n"
$t = $t.Insert($iEnd, $ins)

# 2) 挂 IsVisibleChanged（放事件挂接区，CloseBtn 那段前面）
$anchorBtn = '$n.CloseBtn.Add_MouseLeftButtonDown({ Hide-ToTray })'
$i = $t.IndexOf($anchorBtn)
if ($i -lt 0) { throw '没找到 CloseBtn 事件行' }
$hook = @'
# 采样器降频：所有"显示/隐藏"路径（– / × / 托盘菜单 / 双击 / 单实例 show.request）都会
# 触发这一个事件，不用在每处撒标志。事件在 UI 线程跑，只写一个布尔到 Sync 表，采样器只读。
$script:Win.Add_IsVisibleChanged({
    try { $script:Sync.PanelVisible = [bool]$script:Win.IsVisible } catch { }
})

'@ -replace "`r`n", "`n"
$t = $t.Insert($i, $hook)

# 3) 采样器尾部 sleep 改成动态
$old = @'
      Start-Sleep -Milliseconds 250
    }
}
'@ -replace "`r`n", "`n"
$new = @'
      # 采样器降频：窗口藏着时没必要 1.5Hz 地读 WMI / Get-Counter / NVML / DCHU
      # （静置功耗的大头就在这儿，不是重画）。窗口一露出来立刻回到 250ms，
      # 所以"点开就看到新鲜数字"的手感不变，只有后台闲置时省电。
      $idleMs = $(if ($S.PanelVisible) { 250 } else { 1500 })
      Start-Sleep -Milliseconds $idleMs
    }
}
'@ -replace "`r`n", "`n"
if (-not $t.Contains($old)) { throw '没找到采样器尾部 sleep（可能不止一处 250，需要人工确认）' }
$t = $t.Replace($old, $new)

Set-Text $ui $t
Write-Host '[1/1] ClevoHelper.ps1  Sync.PanelVisible + IsVisibleChanged + 动态 sleep'

Write-Host '--- 语法检查 ---'
$errs = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($ui, [ref]$null, [ref]$errs)
'ClevoHelper.ps1 错误 ' + ($errs | Measure-Object).Count
if ($errs) { $errs | Select-Object -First 3 | ForEach-Object { '   ' + $_.Message } }
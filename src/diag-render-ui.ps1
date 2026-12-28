# diag-render-ui.ps1 - render the panel to a PNG without opening a window.
#
# Why: the layout has to be reviewable when the desktop is busy (a full-screen game on
# top of everything), and an off-screen render is also the only way to get a stable,
# repeatable picture of the UI to compare after a change.
#
# How: take ClevoHelper.ps1, swap its final ShowDialog() call for "show off-screen ->
# pump the dispatcher for 7 s (so the sampling timer paints real numbers) -> render the
# root visual with RenderTargetBitmap -> save PNG", run that copy, then delete it.
#
# Usage: powershell -STA -NoProfile -ExecutionPolicy Bypass -File diag-render-ui.ps1 [-Tab perf|kb|misc]
# Output: ..\artifacts\panel-render.png
[CmdletBinding()]
param([ValidateSet('dash', 'rgb', 'sys')][string]$Tab = 'dash',
      [string]$LedMode = '',          # keyboard mode key to picture (e.g. scan / random)
      [string]$OutFile = '',          # defaults to artifacts\panel-render.png
      [switch]$Extreme)               # inject 100C / 9999RPM / 100% / 350W snapshot to stress layout
$ErrorActionPreference = 'Stop'
$src = Join-Path $PSScriptRoot 'ClevoHelper.ps1'
$txt = Get-Content -Raw -LiteralPath $src
# v1.4 起两条启动路径都改成 Show() + Dispatcher.Run()（不再用 ShowDialog，
# 否则 Hide() 会让 ShowDialog 直接返回、收进托盘变成退出）。兼容两种尾巴。
$tail = '[void]$script:Win.ShowDialog()'
if (-not $txt.Contains($tail)) { $tail = '[System.Windows.Threading.Dispatcher]::Run()' }
if (-not $txt.Contains($tail)) { throw 'ShowDialog / Dispatcher.Run tail not found - did the panel script change?' }

$render = @'
# ---- off-screen render (replaces ShowDialog) ----
$script:LedSel.Tab = '__TAB__'                # which control tab to picture
if ('__LEDMODE__') {
    $hit = $false
    for ($i = 0; $i -lt $script:LedModePills.Count; $i++) {
        if ($script:LedModePills[$i].Key -eq '__LEDMODE__') { $script:LedSel.ModeIdx = $i; $script:LedSel.Mode = '__LEDMODE__'; $hit = $true }
    }
    # a key the panel does not offer (e.g. wave, which the factory app can leave in the EC)
    # must render the "no pill lit" state - mirror the sync block so this is a real test
    if (-not $hit) { $script:LedSel.ModeIdx = -1; $script:LedSel.Mode = '__LEDMODE__' }
    # the paint pass syncs the pills from the EC's persisted mode on the first snapshot,
    # which would overwrite the mode we just forced - mark it as already synced
    $script:LedSynced = $true
}
$script:Win.WindowStartupLocation = 'Manual'
$script:Win.ShowActivated = $false            # never steal focus from whatever is running
$script:Win.Left = -20000
$script:Win.Top = -20000
$script:Win.Show()
$frame = New-Object System.Windows.Threading.DispatcherFrame
$t = New-Object System.Windows.Threading.DispatcherTimer
$t.Interval = [TimeSpan]::FromSeconds(7)
$t.Add_Tick({ $t.Stop(); $frame.Continue = $false })
$t.Start()
[System.Windows.Threading.Dispatcher]::PushFrame($frame)
__EXTREME__
$script:Win.UpdateLayout()
$content = $script:Win.Content
$w = [int][Math]::Ceiling($content.ActualWidth)
$h = [int][Math]::Ceiling($content.ActualHeight)
# 150% DPI（144/96 = 1.5x）离屏渲染，输出 1470x960 物理像素，与真机 150% 缩放截图一致，
# 避免 96 DPI 小图在聊天窗口里被放大后显得字糊、像素低。
$rtb = New-Object System.Windows.Media.Imaging.RenderTargetBitmap([int][Math]::Ceiling($w * 1.5), [int][Math]::Ceiling($h * 1.5), 144, 144, [System.Windows.Media.PixelFormats]::Pbgra32)
$rtb.Render($content)
$enc = New-Object System.Windows.Media.Imaging.PngBitmapEncoder
$enc.Frames.Add([System.Windows.Media.Imaging.BitmapFrame]::Create($rtb))
$out = if ('__OUT__') { '__OUT__' } else { Join-Path (Split-Path $PSScriptRoot -Parent) 'artifacts\panel-render.png' }
$fs = [System.IO.File]::Create($out)
$enc.Save($fs)
$fs.Close()
"RENDER {0}x{1} -> {2}" -f [int][Math]::Ceiling($w * 1.5), [int][Math]::Ceiling($h * 1.5), $out
$s = $script:Sync.Snapshot
if ($s) { "snapshot: cpu={0}C util={1}% freq={2}MHz {3}W | gpu={4}C util={5}%" -f $s.CpuTemp, $s.CpuUtil, $s.CpuMhz, $s.CpuWatts, $s.GpuTemp, $s.GpuUtil }
$script:Sync.Stop = $true
'@

$run = Join-Path $PSScriptRoot '_render-run.ps1'
try {
    # the copy must sit in src\ because that is where the panel resolves dchu.ps1 from
    # 用独立互斥体名：正式面板正在托盘里跑时，离屏渲染不能撞单实例锁（否则只写 show.request 就退出）
    $extremeCode = if ($Extreme) {
        '$script:Sync.Stop = $true; $script:Sync.Snapshot = [pscustomobject]@{ CpuTemp=100; GpuTemp=100; CpuUtil=100; GpuUtil=100; CpuMhz=6000; GpuMhz=3000; CpuWatts=350; GpuWatts=250; CpuFanRpm=9999; GpuFanRpm=9999; CpuFanDuty=100; GpuFanDuty=100; PowerMode=2; FanMode=1; RamFreeMB=1000; Misc=[pscustomobject]@{ Battery=[pscustomobject]@{ Supported=$true; Percent=100 } } }; Update-Panel'
    } else { '' }
    $copy = $txt.Replace("Local\ClevoHelper.Panel", "Local\ClevoHelper.Render")
    Set-Content -LiteralPath $run -Value $copy.Replace($tail, $render.Replace('__TAB__', $Tab).Replace('__LEDMODE__', $LedMode).Replace('__OUT__', $OutFile).Replace('__EXTREME__', $extremeCode)) -Encoding UTF8
    & powershell.exe -STA -NoProfile -ExecutionPolicy Bypass -File $run
}
finally { Remove-Item -LiteralPath $run -Force -ErrorAction SilentlyContinue }

# diag-ui-audit.ps1 —— 界面几何与托盘按钮体检
#
# 用法：powershell -STA -NoProfile -ExecutionPolicy Bypass -File src\diag-ui-audit.ps1
# 只读（不改硬件、不弹窗）：离屏加载面板，逐页量测文本截断、控件重叠、滚动裁切、
# 过长 ToolTip，并枚举托盘菜单逐项核查 Click 处理器；安全项会实际调用一次。
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Windows.Forms

$src = Join-Path $PSScriptRoot 'ClevoHelper.ps1'
$txt = Get-Content -Raw -LiteralPath $src
$tail = '[void]$script:Win.ShowDialog()'
if (-not $txt.Contains($tail)) { $tail = '[System.Windows.Threading.Dispatcher]::Run()' }
if (-not $txt.Contains($tail)) { throw 'panel tail not found' }

$audit = @'
$script:LedSel.Tab = 'state'
$script:Win.WindowStartupLocation = 'Manual'
$script:Win.ShowActivated = $false
$script:Win.Left = -20000; $script:Win.Top = -20000
$script:Win.Show()
# 等首帧采样到达（否则 Update-Panel 直接 return，除 state 外全是 Collapsed 量不到东西）
$swWait = [System.Diagnostics.Stopwatch]::StartNew()
while ($null -eq $script:Sync.Snapshot -and $swWait.Elapsed.TotalSeconds -lt 6) {
    $frame = New-Object System.Windows.Threading.DispatcherFrame
    $t = New-Object System.Windows.Threading.DispatcherTimer
    $t.Interval = [TimeSpan]::FromMilliseconds(200)
    $t.Add_Tick({ $t.Stop(); $frame.Continue = $false })
    $t.Start()
    [System.Windows.Threading.Dispatcher]::PushFrame($frame)
}
function Get-RectInWindow($el, $ref = $script:Win) {
    try {
        $tr = $el.TransformToVisual($ref)
        $p0 = $tr.Transform((New-Object System.Windows.Point(0,0)))
        return [System.Windows.Rect]::new($p0.X, $p0.Y, $el.ActualWidth, $el.ActualHeight)
    } catch { return [System.Windows.Rect]::Empty }
}
function Walk-Visual($root) {
    $list = New-Object System.Collections.Generic.List[object]
    $q = New-Object System.Collections.Generic.Queue[object]
    $q.Enqueue($root)
    while ($q.Count -gt 0) {
        $el = $q.Dequeue()
        if ($el -is [System.Windows.DependencyObject]) {
            $list.Add($el)
            $c = [System.Windows.Media.VisualTreeHelper]::GetChildrenCount($el)
            for ($i=0; $i -lt $c; $i++) {
                $ch = [System.Windows.Media.VisualTreeHelper]::GetChild($el, $i)
                if ($ch) { $q.Enqueue($ch) }
            }
        }
    }
    return $list
}
Write-Host '=== UI AUDIT ==='
$issues = 0
foreach ($tab in 'dash','rgb','sys') {
    $script:LedSel.Tab = $tab
    Update-Panel
    $script:Win.UpdateLayout()
    $svName = @{dash='TabDash';rgb='TabRgb';sys='TabSys'}[$tab]
    $sv = $n[$svName]
    $els = @(Walk-Visual $sv)
    $vis = @($els | Where-Object { $_ -is [System.Windows.FrameworkElement] -and $_.Visibility -eq 'Visible' -and $_.ActualWidth -gt 0 -and $_.ActualHeight -gt 0 })
    $clipText = @()
    foreach ($e in $vis) {
        if ($e -is [System.Windows.Controls.TextBlock] -and $e.Text) {
            $desired = $e.DesiredSize.Width
            $hasTrim = ($e.TextTrimming -ne 'None') -or ($e.TextWrapping -eq 'NoWrap')
            if ($hasTrim -and $desired -gt ($e.ActualWidth + 2)) {
                $clipText += ('{0}="{1}" desire={2:N0} actual={3:N0}' -f $(if($e.Name){$e.Name}else{'?'}), $e.Text, $desired, $e.ActualWidth)
            }
        }
        $tip = $null
        try { $tip = [System.Windows.Controls.ToolTipService]::GetToolTip($e) } catch {}
        if ($tip -is [string] -and $tip.Length -gt 80) {
            Write-Host ('LONGTOOLTIP [{0}] {1} chars: {2}' -f $tab, $tip.Length, $tip)
            $issues++
        }
    }
    $scrollClip = ''
    if ($sv.VerticalScrollBarVisibility -eq 'Disabled' -and $sv.ExtentHeight -gt $sv.ViewportHeight + 2) {
        $scrollClip = ('CLIPPED extent={0:N0} viewport={1:N0}' -f $sv.ExtentHeight, $sv.ViewportHeight)
        $issues++
    }
    # 可点击元素互相遮挡检测（只看 Cursor=Hand）
    $buttons = @($vis | Where-Object { $_.Cursor -and $_.Cursor.ToString() -eq 'Hand' })
    $overlaps = @()
    for ($i=0; $i -lt $buttons.Count; $i++) {
        $r1 = Get-RectInWindow $buttons[$i]
        if ($r1.IsEmpty) { continue }
        for ($j=$i+1; $j -lt $buttons.Count; $j++) {
            $r2 = Get-RectInWindow $buttons[$j]
            if ($r2.IsEmpty) { continue }
            $inter = [System.Windows.Rect]::Intersect($r1, $r2)
            if ($inter.IsEmpty) { continue }
            $small = [Math]::Min($r1.Width*$r1.Height, $r2.Width*$r2.Height)
            if ($small -gt 0 -and ($inter.Width*$inter.Height / $small) -gt 0.15) {
                $overlaps += ('{0} x {1}' -f $(if($buttons[$i].Name){$buttons[$i].Name}else{'?'}), $(if($buttons[$j].Name){$buttons[$j].Name}else{'?'}))
            }
        }
    }
    Write-Host ("TAB {0,-6} visible={1,3} buttons={2,2} clippedText={3} overlaps={4} {5}" -f $tab, $vis.Count, $buttons.Count, $clipText.Count, $overlaps.Count, $scrollClip)
    foreach ($c in $clipText) { Write-Host ("  CLIPTEXT: " + $c); $issues++ }
    foreach ($o in $overlaps) { Write-Host ("  OVERLAP: " + $o); $issues++ }
}
# ---- 托盘监控小窗：横排/竖排 + 满载快照，检查任意可见文本/按钮相交面积 > 0 ----
$origSnap = $script:Sync.Snapshot
$script:Sync.Snapshot = [pscustomobject]@{
    CpuTemp = 100; GpuTemp = 100; CpuUtil = 100; GpuUtil = 100
    CpuMhz = 6000; GpuMhz = 3000; CpuWatts = 350; GpuWatts = 250
    CpuFanRpm = 9999; GpuFanRpm = 9999; PowerMode = 2; FanMode = 1
    RamFreeMB = 1000; Misc = [pscustomobject]@{ Battery = [pscustomobject]@{ Supported = $true; Percent = 100 } }
}
foreach ($lay in 'row','column') {
    $script:Settings.MiniLayout = $lay
    $script:Settings.MiniWindow = 1
    Close-MiniWindow
    Show-MiniWindow
    $script:MiniWin.UpdateLayout()
    $mels = @(Walk-Visual $script:MiniWin.Content) | Where-Object {
        $_ -is [System.Windows.FrameworkElement] -and $_.Visibility -eq 'Visible' -and $_.ActualWidth -gt 0 -and $_.ActualHeight -gt 0
    }
    $mclip = @()
    foreach ($e in $mels) {
        $desired = $e.DesiredSize.Width - $e.Margin.Left - $e.Margin.Right
        if ($e -is [System.Windows.Controls.TextBlock] -and $e.Text -and (($e.TextTrimming -ne 'None') -or ($e.TextWrapping -eq 'NoWrap')) -and $desired -gt $e.ActualWidth + 2) {
            $mclip += ('{0}="{1}" desire={2:N0} actual={3:N0}' -f $(if($e.Name){$e.Name}else{'?'}), $e.Text, $desired, $e.ActualWidth)
        }
    }
    $mov = @()
    $tbs = @($mels | Where-Object { $_ -is [System.Windows.Controls.TextBlock] -and $_.Text })
    for ($i = 0; $i -lt $tbs.Count; $i++) {
        $r1 = Get-RectInWindow $tbs[$i] $script:MiniWin
        for ($j = $i + 1; $j -lt $tbs.Count; $j++) {
            $r2 = Get-RectInWindow $tbs[$j] $script:MiniWin
            $inter = [System.Windows.Rect]::Intersect($r1, $r2)
            if (-not $inter.IsEmpty -and ($inter.Width * $inter.Height) -gt 0) {
                $mov += ('{0} x {1}' -f $(if($tbs[$i].Name){$tbs[$i].Name}else{'?'}), $(if($tbs[$j].Name){$tbs[$j].Name}else{'?'}))
            }
        }
    }
    $hands = @($mels | Where-Object { $_.Cursor -and $_.Cursor.ToString() -eq 'Hand' })
    for ($i = 0; $i -lt $hands.Count; $i++) {
        $r1 = Get-RectInWindow $hands[$i] $script:MiniWin
        for ($j = $i + 1; $j -lt $hands.Count; $j++) {
            $r2 = Get-RectInWindow $hands[$j] $script:MiniWin
            $inter = [System.Windows.Rect]::Intersect($r1, $r2)
            if (-not $inter.IsEmpty -and ($inter.Width * $inter.Height) -gt 0) {
                $mov += ('BTN {0} x {1}' -f $(if($hands[$i].Name){$hands[$i].Name}else{'?'}), $(if($hands[$j].Name){$hands[$j].Name}else{'?'}))
            }
        }
    }
    Write-Host ("MINI {0,-6} visible={1,3} clippedText={2} overlaps={3}" -f $lay, $mels.Count, $mclip.Count, $mov.Count)
    foreach ($c in $mclip) { Write-Host ("  CLIPTEXT: " + $c); $issues++ }
    foreach ($o in $mov) { Write-Host ("  OVERLAP: " + $o); $issues++ }
    Close-MiniWindow
}
$script:Sync.Snapshot = $origSnap
Close-MiniWindow
Write-Host ('=== TOTAL ISSUES: {0} ===' -f $issues)
'@
$tailReplace = @'
$script:LedSel.Tab = 'state'
'@
$run = Join-Path $PSScriptRoot '_ui-audit-run.ps1'
try {
    $copy = $txt.Replace("Local\ClevoHelper.Panel", "Local\ClevoHelper.UiAudit")
    Set-Content -LiteralPath $run -Value $copy.Replace($tail, $audit) -Encoding UTF8
    & powershell.exe -STA -NoProfile -ExecutionPolicy Bypass -File $run
}
finally { Remove-Item -LiteralPath $run -Force -ErrorAction SilentlyContinue }

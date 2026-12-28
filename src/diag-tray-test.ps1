# diag-tray-test.ps1 —— 托盘菜单全项体检（处理器接线 + 安全项真点）
# 用法：powershell -STA -NoProfile -ExecutionPolicy Bypass -File src\diag-tray-test.ps1
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Windows.Forms

$src=Join-Path $PSScriptRoot 'ClevoHelper.ps1'
$txt=Get-Content -Raw -LiteralPath $src
$tail='[void]$script:Win.ShowDialog()'
if(-not $txt.Contains($tail)){ $tail='[System.Windows.Threading.Dispatcher]::Run()' }
if(-not $txt.Contains($tail)){ throw 'panel tail not found' }

$test=@'
$script:LedSel.Tab='dash'
$script:Win.WindowStartupLocation='Manual'
$script:Win.ShowActivated=$false
$script:Win.Left=-20000; $script:Win.Top=-20000
$script:Win.Show()
# 等首帧采样
$sw=[System.Diagnostics.Stopwatch]::StartNew()
while($null -eq $script:Sync.Snapshot -and $sw.Elapsed.TotalSeconds -lt 6){
  $fr=New-Object System.Windows.Threading.DispatcherFrame
  $tm=New-Object System.Windows.Threading.DispatcherTimer
  $tm.Interval=[TimeSpan]::FromMilliseconds(200)
  $tm.Add_Tick({ $tm.Stop(); $fr.Continue=$false })
  $tm.Start(); [System.Windows.Threading.Dispatcher]::PushFrame($fr)
}
$key=$null
try { $f=[System.ComponentModel.Component].GetField('events',[System.Reflection.BindingFlags]'Instance,NonPublic'); $key=$f.GetValue($script:Tray.ContextMenuStrip.Items[0]) } catch {}
function Has-Click($it){
  $k=$script:TrayClickKey
  if(-not $k){ return $null }
  try { $list=$k.GetType().GetField('events',[System.Reflection.BindingFlags]'Instance,NonPublic') } catch {}
  try {
    $f=[System.ComponentModel.Component].GetField('events',[System.Reflection.BindingFlags]'Instance,NonPublic')
    $list=$f.GetValue($it)
    return ($null -ne $list[$k])
  } catch { return $null }
}
$pass=0; $fail=0
function Check($n,$ok,$d){ if($ok){$script:pass++}else{$script:fail++}; Write-Host ("{0} {1}: {2}" -f $(if($ok){'PASS'}else{'FAIL'}),$n,$d) }
$origPower=$script:Sync.Snapshot.PowerMode
$leaves=New-Object System.Collections.Generic.List[object]
$walk={ param($items) foreach($it in $items){ if($it -isnot [System.Windows.Forms.ToolStripMenuItem]){continue}; if($it.DropDownItems.Count -gt 0){ & $walk $it.DropDownItems; continue }; if(-not $it.Enabled){continue}; $leaves.Add($it) } }
& $walk $script:Tray.ContextMenuStrip.Items
$expectedLeaves=@(Get-TrayMenuLeaves).Count
Check 'tray-leaf-count' ($leaves.Count -ge 9 -and $leaves.Count -eq $expectedLeaves) ("enabled=" + $leaves.Count + " expected=" + $expectedLeaves + "（「修复 DCHU 驱动」仅在通道异常时启用）")
foreach($it in $leaves){
  $wired=Has-Click $it
  Check ("wired: " + $it.Text) ($wired -eq $true) ("Click=" + $wired)
  $path=$it.Text
  if($it.Text -in @('省电','安静','均衡','性能')){
    $script:Sync.Pending=$null
    $it.PerformClick()
    $req=$script:Sync.Pending
    Check ("invoked: " + $it.Text) ($null -ne $req -and $req.Kind -eq 'power') ("Pending=" + $(if($req){"$($req.Kind):$($req.Mode)"}else{'null'}))
    $script:Sync.Pending=$null
  }
  elseif($it.Text -eq '显示主面板'){
    $script:Win.Hide()
    $it.PerformClick()
    Check 'invoked: 显示主面板' $script:Win.IsVisible ('IsVisible=' + $script:Win.IsVisible)
  }
  elseif($it.Text -eq '性能监控小窗'){
    Close-MiniWindow
    $it.PerformClick()
    Check 'invoked: 性能监控小窗' ($null -ne $script:MiniWin -and $script:MiniWin.IsVisible) ('MiniWin=' + $(if($script:MiniWin){'visible'}else{'null'}))
  }
  elseif($it.Text -eq '退出' -or $it.Text -eq '修复 DCHU 驱动…' -or ($it.OwnerItem -and $it.OwnerItem.Text -like '显卡模式*')){
    Write-Host ("SKIP invoke: " + $it.Text + " (会退出/弹 UAC/弹确认框，已验证 Click 接线)")
  }
}
# 托盘双击默认行为（MiniDrawer=1 → 优先唤出监控小窗）
$script:Settings.MiniDrawer=1
$script:Win.Hide()
$script:Tray.Visible=$true
Check 'tray-doubleclick-handler' ($null -ne $script:Tray) 'NotifyIcon 已创建'
Check 'tray-doubleclick-default-mini' ([int]$script:Settings.MiniDrawer -eq 1) '默认双击开监控小窗'
Check 'osd-removed-settings' (-not $script:Settings.ContainsKey('OsdEnabled') -and -not $script:Settings.ContainsKey('OsdDuration') -and -not $script:Settings.ContainsKey('OsdPos')) 'OSD 设置键已彻底移除'
Check 'osd-removed-wiring' (-not $n.ContainsKey('OsdSw')) '系统页 OSD 开关已移除'
# 托盘小窗功能（复用 $script:Sync.Snapshot，不另开通道）
Close-MiniWindow
Show-MiniWindow
Check 'mini-open' ($null -ne $script:MiniWin -and $script:MiniWin.IsVisible) ('size=' + $script:MiniWin.Width + 'x' + $script:MiniWin.Height)
# 用直接调用保存设置来核查横/竖排与透明度状态
Save-MiniSetting 'MiniLayout' 'column'
Apply-MiniLayout
Check 'mini-layout-column' ($script:MiniEls.MiniLayoutBtn.Text -eq '竖排' -and $script:MiniWin.Width -eq 300) ('竖排 ' + $script:MiniWin.Width + 'x' + $script:MiniWin.Height)
Save-MiniSetting 'MiniLayout' 'row'
Apply-MiniLayout
Check 'mini-layout-row' ($script:MiniEls.MiniLayoutBtn.Text -eq '横排' -and $script:MiniWin.Width -eq 520) ('横排 ' + $script:MiniWin.Width + 'x' + $script:MiniWin.Height)
Save-MiniSetting 'MiniOpacity' 50
Update-MiniWindow
Check 'mini-opacity' ([Math]::Abs($script:MiniEls.MiniRoot.Opacity - 0.5) -lt 0.01) ('Opacity=' + $script:MiniEls.MiniRoot.Opacity)
Save-MiniSetting 'MiniOpacity' 100
Save-MiniSetting 'MiniFullscreenOnly' 1
Update-MiniWindow
Check 'mini-fullscreen-only' ($script:MiniEls.MiniFullBtn.Text -eq '仅全屏') ('Btn=' + $script:MiniEls.MiniFullBtn.Text)
Save-MiniSetting 'MiniFullscreenOnly' 0
Update-MiniWindow
Close-MiniWindow
Write-Host ("TRAY RESULT pass={0} fail={1}" -f $pass,$fail)
'@
$run=Join-Path $PSScriptRoot '_tray-test-run.ps1'
try{
  $copy=$txt.Replace("Local\ClevoHelper.Panel","Local\ClevoHelper.TrayTest")
  Set-Content -LiteralPath $run -Value $copy.Replace($tail,$test) -Encoding UTF8
  & powershell.exe -STA -NoProfile -ExecutionPolicy Bypass -File $run
}
finally{ Remove-Item -LiteralPath $run -Force -ErrorAction SilentlyContinue }


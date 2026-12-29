# r21: 亮度滑杆改成「拖动只预览、停手写一次」
# 现状：拖动中每 120ms 调一次 Request-Misc -> 采样器 Set-ScreenBrightness（WMI 写 + 前后各读一次），
#       一秒八次，写 WMI 亮度会把显示管线占住，滑杆就一顿一顿。
# 改法：拖动中一次都不写；键盘/单击改值用 260ms 防抖，停手后写一次；松手立刻写一次。
$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
$bak = $f + '.bak-r21'
if (-not (Test-Path $bak)) { Copy-Item $f $bak }

$raw = [System.IO.File]::ReadAllText($f, [System.Text.Encoding]::UTF8)
$text = $raw.Replace("`r`n", "`n")
$L = [System.Collections.Generic.List[string]]::new()
foreach ($line in $text.Split("`n")) { [void]$L.Add($line) }

function At([int]$n) { return [string]$L[$n - 1] }
function Must([int]$n, [string]$like, [string]$what) {
    if ((At $n) -notlike ('*' + $like + '*')) {
        throw ("锚点不符：{0} 第 {1} 行不是 '{2}'，实际是「{3}」" -f $what, $n, $like, (At $n))
    }
}

# 1) 删除旧的 120ms 时间闸与两个事件，替换为新实现（原 1851..1875 行，1-based）
Must 1851 '$script:BrightDragging = $false' '闸门起点'
Must 1875 '})' 'DragCompleted 结尾'

$new = @'
$script:BrightDragging = $false      # 正在拖：此时只改数字，绝不写硬件
$script:BrightSyncing = $false       # 面板自己给滑块赋值时，别把这次赋值当成用户操作再写一遍
# 亮度是 WMI 写（每次都先读再写，单次 100–300ms），一秒写八次就会把显示管线占满，
# 表现出来就是"滑杆一顿一顿"。所以：拖动中一次都不写；单击/键盘改值走 260ms 防抖；
# 松手补最后一发。和电池页充电轨道的"拖动只预览、松手写一次"是同一条规矩。
$script:BrightDebounce = New-Object System.Windows.Threading.DispatcherTimer
$script:BrightDebounce.Interval = [TimeSpan]::FromMilliseconds(260)
$script:BrightDebounce.Add_Tick({
    $script:BrightDebounce.Stop()
    if ($script:BrightDragging) { return }
    Request-Misc -Sub 'bright' -Value ([int][Math]::Round($n.BrightSlider.Value))
})
$n.BrightSlider.Add_ValueChanged({
    if ($script:BrightSyncing) { return }             # 这一下是面板同步读回值，不是用户在拖
    $v = [int][Math]::Round($n.BrightSlider.Value)
    $script:MiscSel.Bright = $v
    $n.BrightVal.Text = '{0}%' -f $v                    # 立刻显示，不等写入
    if ($script:BrightDragging) { return }              # 拖动中只预览，不写硬件
    $script:BrightDebounce.Stop()
    $script:BrightDebounce.Start()
})
$n.BrightSlider.AddHandler([System.Windows.Controls.Primitives.Thumb]::DragStartedEvent,
    [System.Windows.RoutedEventHandler]{
        $script:BrightDragging = $true
        $script:BrightDebounce.Stop()
        $n.StatusText.Text = '正在调屏幕亮度…'
        $n.StatusText.Foreground = Get-Brush '#FF8A93A6'
    })
$n.BrightSlider.AddHandler([System.Windows.Controls.Primitives.Thumb]::DragCompletedEvent,
    [System.Windows.RoutedEventHandler]{
        $script:BrightDragging = $false
        $script:BrightDebounce.Stop()
        Request-Misc -Sub 'bright' -Value ([int][Math]::Round($n.BrightSlider.Value))   # 松手写一次（带校验）
    })
'@ -split "`n"

# 尾部如果被 @' 吃成空行，去掉结尾多余空行
while ($new.Count -gt 0 -and $new[$new.Count - 1] -eq '') { $new = $new[0..($new.Count - 2)] }

$out = [System.Collections.Generic.List[string]]::new()
for ($i = 0; $i -lt 1850; $i++) { [void]$out.Add($L[$i]) }
foreach ($x in $new) { [void]$out.Add($x) }
for ($i = 1875; $i -lt $L.Count; $i++) { [void]$out.Add($L[$i]) }

$res = ($out -join "`n").Replace("`n", "`r`n")
$enc = New-Object System.Text.UTF8Encoding($true)
[System.IO.File]::WriteAllText($f, $res, $enc)

Write-Host ('行长：{0} -> {1}' -f $L.Count, $out.Count)
Write-Host ('BrightTickMs 残留：{0} 处（应为 0）' -f (Select-String -Path $f -Pattern 'BrightTickMs' -SimpleMatch:$false).Count)
Write-Host ('BrightDebounce 出现：{0} 处（应为 3）' -f (Select-String -Path $f -Pattern 'BrightDebounce').Count)

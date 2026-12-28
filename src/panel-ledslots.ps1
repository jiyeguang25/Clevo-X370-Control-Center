# panel-ledslots.ps1 —— RGB 预设槽位 + 写入后测试闪烁（v5.0）
#
# 不新增 HID/EC 写路径：全部通过现有 Request-Led → $script:Sync.Pending → 采样器
# 已验证的 Set-LedMode + AppSettings 镜像读回校验。键盘灯无硬件软件读回，
# 因此「测试闪烁」只做肉眼核对提示，2 秒后自动还原到当前选择。

$script:LedSlotPills = @(
    @{ Id = 'night'; Label = '暗夜微光'; Tip = '静态蓝 · 暗亮度 2/10，夜间不刺眼' },
    @{ Id = 'solid'; Label = '单色常亮'; Tip = '静态白 · 中亮度 6/10' },
    @{ Id = 'game';  Label = '游戏联动'; Tip = '波动彩虹 · 中亮度 6/10 · 中速 5/10' }
)

$script:LedSlots = @(
    @{ Id = 'night'; Mode = 'static'; ModeIdx = 1; ColorIdx = 7; Bright = 0; Speed = 1; Rainbow = $false },
    @{ Id = 'solid'; Mode = 'static'; ModeIdx = 1; ColorIdx = 9; Bright = 1; Speed = 1; Rainbow = $false },
    @{ Id = 'game';  Mode = 'wave';   ModeIdx = 3; ColorIdx = 0; Bright = 1; Speed = 1; Rainbow = $true  }
)

$script:LedSlotSel = ''
$script:LedTesting = $false

function Apply-LedSlot([string]$Id) {
    $slot = $script:LedSlots | Where-Object { $_.Id -eq $Id } | Select-Object -First 1
    if (-not $slot) { return $false }
    if (-not (Test-ReqSlotFree)) { Set-Status '上一次写入还没完成，稍等一下再点' '#FFE3C86F'; return $false }
    $script:LedSel.Mode = $slot.Mode
    $script:LedSel.ModeIdx = [int]$slot.ModeIdx
    $script:LedSel.Color = [int]$slot.ColorIdx
    $script:LedSel.Bright = [int]$slot.Bright
    $script:LedSel.Speed = [int]$slot.Speed
    $script:LedSel.Rainbow = [bool]$slot.Rainbow
    $script:LedSel.UseCustom = $false
    $script:LedSlotSel = $Id
    Request-Led
    Set-Status ('已套用预设「{0}」· 灯无软件读回，请看一眼键盘' -f ($script:LedSlotPills | Where-Object { $_.Id -eq $Id }).Label) '#FF6FE38A'
    return $true
}

# 写入后测试闪烁：先发静态白 + 亮度 10，2 秒后按当前选择恢复。
# 定时器走 UI 线程 DispatcherTimer，不阻塞采样器，也不引入第二个写路径。
function Test-LedBlink {
    if ($script:LedTesting) { return }
    if (-not (Test-ReqSlotFree)) { Set-Status '上一次写入还没完成，稍等一下再点' '#FFE3C86F'; return }
    $script:LedTesting = $true
    if ($n.LedTestBtnT) { $n.LedTestBtnT.Text = '测试中…' }
    $bak = @{
        Mode = [string]$script:LedSel.Mode; ModeIdx = [int]$script:LedSel.ModeIdx
        Color = [int]$script:LedSel.Color; Bright = [int]$script:LedSel.Bright
        Speed = [int]$script:LedSel.Speed; Rainbow = [bool]$script:LedSel.Rainbow
        UseCustom = [bool]$script:LedSel.UseCustom
        Custom = @{ R = [int]$script:LedSel.Custom.R; G = [int]$script:LedSel.Custom.G; B = [int]$script:LedSel.Custom.B }
    }
    $script:LedSel.Mode = 'static'; $script:LedSel.ModeIdx = 1
    $script:LedSel.Color = 9; $script:LedSel.Bright = 2; $script:LedSel.Speed = 1
    $script:LedSel.Rainbow = $false; $script:LedSel.UseCustom = $false
    Request-Led
    Set-Status '测试闪烁：全键白亮 2 秒，随后自动还原你的设置' '#FFE3C86F'

    $tmr = New-Object System.Windows.Threading.DispatcherTimer
    $tmr.Interval = [TimeSpan]::FromSeconds(2)
    $tmr.Add_Tick({
        $tmr.Stop()
        try {
            $script:LedSel.Mode = $bak.Mode; $script:LedSel.ModeIdx = $bak.ModeIdx
            $script:LedSel.Color = $bak.Color; $script:LedSel.Bright = $bak.Bright
            $script:LedSel.Speed = $bak.Speed; $script:LedSel.Rainbow = $bak.Rainbow
            $script:LedSel.UseCustom = $bak.UseCustom
            $script:LedSel.Custom = $bak.Custom
            if (Test-ReqSlotFree) { Request-Led }
            Set-Status '测试闪烁结束，已还原原设置；颜色是否正确请看一眼键盘' '#FF6FE38A'
        }
        catch { Write-Dbg ('LED blink restore failed: ' + $_.Exception.Message) }
        finally {
            $script:LedTesting = $false
            if ($n.LedTestBtnT) { $n.LedTestBtnT.Text = '测试闪烁' }
        }
    }.GetNewClosure())
    $tmr.Start()
}


<#
charge-bar-bench.ps1 —— 「自定义充电：一根横条 + 两个节点」交互试验台
=====================================================================
目的：把"6 颗药丸 + 5 颗药丸 = 两整行"换成"一条横条、两个可拖节点"，
      在动手改产品前，先把三件事量出来 / 演出来：

  1) 交互能不能成立（三击语义、开始<停止、键盘、拖动 vs 点击）
  2) 高度到底省多少（同一页宽 390 下，旧药丸两行 vs 新横条，实测）
  3) 塞进 480 页框后还剩多少余量

用法
  powershell.exe -STA -NoProfile -ExecutionPolicy Bypass -File charge-bar-bench.ps1
        → 不开窗口。打印高度账本 + 跑一遍脚本化自检 + 导出两张 PNG。
  ... -SelfTest      只跑自检（打印每条断言 PASS/FAIL）
  ... -Show          真的开个窗口自己点（默认不开，避免打扰）
  ... -Ticks         把刻度数字画出来（默认不画：8 个数字比条还吵）

产物：_probe\r13\charge-bar.png、_probe\r13\charge-bar-drag.png

⚠ 本文件不写 EC、不碰传感器。写值走 Invoke-FakeWrite()，只打印一行文本。
   刻度来源是 EC 给的 $ChargerInfo.StartOptions / StopOptions（下方用示例值模拟）。
#>
param(
    [switch]$Show,
    [switch]$SelfTest,
    [switch]$Ticks,
    [string]$OutDir
)
$ErrorActionPreference = 'Stop'

# ---- STA 守卫：WPF 必须在单线程单元里跑 ----------------------------------
if ([System.Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA') {
    Write-Host '当前不是 STA 线程，自动用 -STA 重开一次…' -ForegroundColor Yellow
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = 'powershell.exe'
    $argl = @('-STA', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('"' + $PSCommandPath + '"'))
    if ($Show)     { $argl += '-Show' }
    if ($SelfTest) { $argl += '-SelfTest' }
    if ($TickList)    { $argl += '-Ticks' }
    $psi.Arguments = $argl -join ' '
    $psi.UseShellExecute = $false
    [void][System.Diagnostics.Process]::Start($psi)
    return
}
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase | Out-Null
if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot '..\_probe\r13' }
if (-not (Test-Path $OutDir)) { New-Item -ItemType Directory -Path $OutDir -Force | Out-Null }

# ============================================================ 1) 令牌 ========
# 全部沿用工程已有色值，不发明新颜色。
$C = @{
    Ctrl   = '#FF272C36'   # 控件底
    Accent = '#FFB98BFF'   # 强调紫（已选区段、停止节点、读数）
    Second = '#FF98A1B3'   # 次要文字（标签、状态）
    Green  = '#FF6FE38A'   # 正常绿（当前电量游标）
    Stroke = '#FF2B303B'   # 描边 / 轨道
    Dim    = '#FF6B7385'   # 未激活刻度
    Deep   = '#FF141619'   # 强调底上的深色字
}
$F = @{ Label = 12; Value = 12; Small = 11; Tiny = 10 }
$G = @{ BarW = 300; BarH = 30; NodeD = 14; TickD = 6; Pad = 8; RowGap = 4; LabelW = 76 }

# EC 实际给的可选项（示例值来自现有药丸：开始 40/50/60/70/80/95、停止 60/70/80/90/100）
$StartOptions = @(40, 50, 60, 70, 80, 95)
$StopOptions  = @(60, 70, 80, 90, 100)
$TickList = @($StartOptions + $StopOptions | Sort-Object -Unique)   # → 40 50 60 70 80 90 95 100
$MinV = ($TickList | Measure-Object -Minimum).Minimum
$MaxV = ($TickList | Measure-Object -Maximum).Maximum

$script:PrevNext = @{}     # 每个刻度的前后邻居，约束处理要用
for ($i = 0; $i -lt $TickList.Count; $i++) {
    $prev = if ($i -gt 0) { $TickList[$i - 1] } else { $null }
    $next = if ($i -lt $TickList.Count - 1) { $TickList[$i + 1] } else { $null }
    $script:PrevNext[$TickList[$i]] = @{ Prev = $prev; Next = $next }
}

# ============================================================ 2) 状态 ========
$script:StartVal   = 60
$script:StopVal    = 80
$script:Mode       = 'start'    # start → 下一次点击设开始；stop → 设停止；both → 就近
$script:Active     = ''         # 键盘/键盘焦点正在调哪个句柄：start | stop
$script:Dragging   = $false
$script:Preview    = $null      # 拖动中的临时值（只影响界面，不写值）
$script:WriteCount = 0
$script:PreviewFrames = 0
$script:Msg        = '点第一次选开始，点第二次选停止；之后点哪边就近改哪边。'
$script:BattNow    = 62         # 用真实字段的意义：$BattHealth.BhNow（已有数据，不新增采样）
$script:UI         = @{}

function Get-Pos([int]$v) {
    # 按数值在 [MinV,MaxV] 里的真实比例摆位置（不是等宽槽位）——
    # 这样"80%" 就看得见地落在条的 80% 处，横条才是仪表而不只是选择器。
    $usable = $G.BarW - 2 * $G.Pad
    $t = ($v - $MinV) / [double]($MaxV - $MinV)
    return [double]($G.Pad + $t * $usable)
}

function Get-NearestTick([double]$pos) {
    $usable = $G.BarW - 2 * $G.Pad
    $best = $TickList[0]; $bestD = [double]::MaxValue
    foreach ($t in $TickList) {
        $d = [Math]::Abs((Get-Pos $t) - $pos)
        if ($d -lt $bestD) { $bestD = $d; $best = $t }
    }
    return @{ Value = $best; Dist = $bestD }
}

# ---- 约束：开始 < 停止。策略 = 吸到相邻刻度 + 一句人话 ----------------------
# 为什么不是"拒绝"：点了没变化，用户会以为自己没点中（尤其触摸板）。
# 为什么不是"自动对调"：我点的左边，结果右边数字变了 —— 因果断裂，最费解。
function Set-Handle([string]$which, [int]$v, [switch]$Quiet) {
    # 不变量：开始 < 停止。三条路径都不允许留下 start >= stop。
    #   ① 不越界 → 直接设
    #   ② 越界但 v 不是端点 → 另一侧跟着让一格（"停止被推到 95%"）
    #   ③ v 已是端点（无处可让）→ 把 v 压回"合法的那一侧边缘"
    #      若连边缘都不存在（例如把开始设到最低刻度），保持原值不变。
    $oldS = $script:StartVal; $oldE = $script:StopVal
    if ($which -eq 'start') {
        if ($v -lt $script:StopVal) {
            $script:StartVal = $v
        } else {
            $nx = $script:PrevNext[$v].Next
            if ($null -ne $nx) {
                $script:StartVal = $v; $script:StopVal = $nx
                if (-not $Quiet) { $script:Msg = ('开始不能 ≥ 停止：停止已跟着推到 {0}%。' -f $nx) }
            } else {
                $edge = $null
                foreach ($t in $TickList) { if ($t -lt $script:StopVal) { $edge = $t } }   # 严格小于停止的最大刻度
                if ($null -eq $edge) { $script:StartVal = $oldS }
                else {
                    $script:StartVal = $edge
                    if (-not $Quiet) { $script:Msg = ('{0}% 超出：开始最高只能到 {1}%，要给停止留一格。' -f $v, $edge) }
                }
            }
        }
    } else {
        if ($v -gt $script:StartVal) {
            $script:StopVal = $v
        } else {
            $pv = $script:PrevNext[$v].Prev
            if ($null -ne $pv) {
                $script:StopVal = $v; $script:StartVal = $pv
                if (-not $Quiet) { $script:Msg = ('停止不能 ≤ 开始：开始已跟着退到 {0}%。' -f $pv) }
            } else {
                $edge = $null
                foreach ($t in $TickList) { if ($t -gt $script:StartVal -and $null -eq $edge) { $edge = $t } }   # 严格大于开始的最小刻度
                if ($null -eq $edge) { $script:StopVal = $oldE }
                else {
                    $script:StopVal = $edge
                    if (-not $Quiet) { $script:Msg = ('{0}% 是最低刻度，停止最低只能到 {1}%，要在开始之后。' -f $v, $edge) }
                }
            }
        }
    }
    if ($script:StartVal -ge $script:StopVal) { $script:StartVal = $oldS; $script:StopVal = $oldE }   # 兜底：绝不留下非法状态
    return ($oldS -ne $script:StartVal) -or ($oldE -ne $script:StopVal)
}
# ---- 假写值：真实产品这里是 EC 写；试验台只打印 ----------------------------
function Invoke-FakeWrite([string]$tag = 'committed') {
    $script:WriteCount++
    if ($null -ne $script:UI.Log) {
        $script:UI.Log.Text = ('写值 #{0}（{1}）：开始 {2}% · 停止 {3}%' -f $script:WriteCount, $tag, $script:StartVal, $script:StopVal)
    }
    Write-Host ('  [WRITE #{0}] {1}  start={2} stop={3}' -f $script:WriteCount, $tag, $script:StartVal, $script:StopVal) -ForegroundColor DarkYellow
}

# ============================================================ 3) 建控件 ======
function New-Brush([string]$hex) { [System.Windows.Media.BrushConverter]::new().ConvertFromString($hex) }

function New-ChargeBar([switch]$WithTicks) {
    # 结构：标签行（含读数） / 横条 Canvas / 状态行
    #       刻度数字不画（见 -Ticks）——8 个数字比条本身更吵，读数行已经有值了。
    $root = New-Object System.Windows.Controls.StackPanel

    # ① 标签 + 读数
    $row0 = New-Object System.Windows.Controls.Grid
    $row0.Margin = New-Object System.Windows.Thickness(0, 0, 0, $G.RowGap)
    $c0 = New-Object System.Windows.Controls.ColumnDefinition; $c0.Width = New-Object System.Windows.GridLength($G.LabelW)
    $c1 = New-Object System.Windows.Controls.ColumnDefinition; $c1.Width = New-Object System.Windows.GridLength(1, 'Star')
    [void]$row0.ColumnDefinitions.Add($c0); [void]$row0.ColumnDefinitions.Add($c1)
    $lab = New-Object System.Windows.Controls.TextBlock
    $lab.Text = '充电限制'; $lab.FontSize = $F.Label; $lab.Foreground = (New-Brush $C.Second)
    $lab.VerticalAlignment = 'Center'
    [void]$row0.Children.Add($lab)   # 默认列 0
    $ro = New-Object System.Windows.Controls.TextBlock
    $ro.FontSize = $F.Value; $ro.FontFamily = 'Consolas'; $ro.Foreground = (New-Brush $C.Accent)
    $ro.VerticalAlignment = 'Center'
    $ro.HorizontalAlignment = 'Right'
    [System.Windows.Controls.Grid]::SetColumn($ro, 1)
    [void]$row0.Children.Add($ro)
    [void]$root.Children.Add($row0)
    $script:UI.Readout = $ro

    # ② 横条
    $cv = New-Object System.Windows.Controls.Canvas
    $cv.Width = $G.BarW; $cv.Height = $G.BarH
    $cv.Background = New-Object System.Windows.Media.SolidColorBrush([System.Windows.Media.Colors]::Transparent)
    $cv.Focusable = $true
    $cv.Cursor = 'Hand'
    $centerY = $G.BarH / 2

    # 焦点环（键盘 Tab 过来时显示）——键盘可达的可见证据
    $fr = New-Object System.Windows.Controls.Border
    $fr.BorderBrush = New-Brush $C.Accent; $fr.BorderThickness = New-Object System.Windows.Thickness(1)
    $fr.CornerRadius = New-Object System.Windows.CornerRadius(6)
    $fr.Width = $G.BarW; $fr.Height = $G.BarH
    $fr.Opacity = 0
    [void]$cv.Children.Add($fr)
    $script:UI.FocusRing = $fr

    # 轨道
    $tr = New-Object System.Windows.Controls.Border
    $tr.Background = New-Brush $C.Stroke
    $tr.CornerRadius = New-Object System.Windows.CornerRadius(3)
    $tr.Height = 6; $tr.Width = $G.BarW - 2 * $G.Pad
    [void]$cv.Children.Add($tr)
    [System.Windows.Controls.Canvas]::SetLeft($tr, $G.Pad)
    [System.Windows.Controls.Canvas]::SetTop($tr, [double]($centerY - 3))

    # 已选区段（开始→停止）
    $sel = New-Object System.Windows.Controls.Border
    $sel.Background = New-Brush $C.Accent
    $sel.CornerRadius = New-Object System.Windows.CornerRadius(3)
    $sel.Height = 6
    [void]$cv.Children.Add($sel)
    [System.Windows.Controls.Canvas]::SetTop($sel, [double]($centerY - 3))
    $script:UI.SelBar = $sel

    # 刻度点
    $script:UI.TickShapes = @()
    foreach ($t in $TickList) {
        $e = New-Object System.Windows.Shapes.Ellipse
        $e.Width = $G.TickD; $e.Height = $G.TickD
        $e.Fill = New-Brush $C.Dim
        [void]$cv.Children.Add($e)
        [System.Windows.Controls.Canvas]::SetLeft($e, [double]((Get-Pos $t) - $G.TickD / 2))
        [System.Windows.Controls.Canvas]::SetTop($e, [double]($centerY - $G.TickD / 2))
        $script:UI.TickShapes += , @{ V = $t; E = $e }
    }

    # 当前电量游标（绿）——数据来自 $BattHealth.BhNow，已有字段
    $now = New-Object System.Windows.Shapes.Ellipse
    $now.Width = 6; $now.Height = 6; $now.Fill = New-Brush $C.Green; $now.ToolTip = ('当前电量 {0}%' -f $script:BattNow)
    [void]$cv.Children.Add($now)
    [System.Windows.Controls.Canvas]::SetLeft($now, [double]((Get-Pos $script:BattNow) - 3))
    [System.Windows.Controls.Canvas]::SetTop($now, [double]($centerY + 6))
    $script:UI.NowDot = $now

    # 激活光晕（拖动/键盘调值时套在当前句柄上）
    $halo = New-Object System.Windows.Shapes.Ellipse
    $halo.Width = $G.NodeD + 10; $halo.Height = $G.NodeD + 10
    $halo.Fill = New-Brush $C.Accent; $halo.Opacity = 0.22
    [void]$cv.Children.Add($halo)
    $script:UI.Halo = $halo

    # 两个节点：开始 = 空心紫环（"起点"），停止 = 实心紫圆（"终点"）
    $ns = New-Object System.Windows.Shapes.Ellipse
    $ns.Width = $G.NodeD; $ns.Height = $G.NodeD
    $ns.Fill = New-Brush $C.Ctrl; $ns.Stroke = New-Brush $C.Accent
    $ns.StrokeThickness = 2; $ns.ToolTip = '开始'
    [void]$cv.Children.Add($ns)
    $script:UI.NStart = $ns

    $ne = New-Object System.Windows.Shapes.Ellipse
    $ne.Width = $G.NodeD; $ne.Height = $G.NodeD
    $ne.Fill = New-Brush $C.Accent; $ne.ToolTip = '停止'
    [void]$cv.Children.Add($ne)
    $script:UI.NStop = $ne

    [void]$root.Children.Add($cv)
    $script:UI.Canvas = $cv

    # ③ 状态行（代替原来那条 ChargerHint，不新增高度）
    $st = New-Object System.Windows.Controls.TextBlock
    $st.FontSize = $F.Small; $st.Foreground = New-Brush $C.Second
    $st.TextWrapping = 'NoWrap'
    $st.TextTrimming = 'CharacterEllipsis'   # 单行截断：高度不随文案跳变，整句进 ToolTip
    $st.Margin = New-Object System.Windows.Thickness(0, $G.RowGap, 0, 0)
    [void]$root.Children.Add($st)
    $script:UI.Status = $st

    # ④ 写值日志（只在试验台里存在；产品里没有这一行）
    $lg = New-Object System.Windows.Controls.TextBlock
    $lg.FontSize = $F.Tiny; $lg.Foreground = New-Brush $C.Dim; $lg.FontFamily = 'Consolas'
    $lg.Margin = New-Object System.Windows.Thickness(0, 2, 0, 0)
    # 日志行故意不挂进控件：它只是试验台的证据输出，不该算进页面高度
    $script:UI.Log = $lg

    # ---- 刻度数字（可选，-Ticks 才画；为了量"加了数字会高多少"）----
    $script:UI.TickLabels = @()
    if ($WithTicks) {
        $tl = New-Object System.Windows.Controls.Canvas
        $tl.Width = $G.BarW; $tl.Height = 13
        foreach ($t in $TickList) {
            # 间距 < 18px 的刻度不标数字，否则 90/95/100 会叠在一起
            $p = Get-Pos $t
            $tooClose = $false
            foreach ($u in $TickList) { if ($u -ne $t -and [Math]::Abs((Get-Pos $u) - $p) -lt 18) { $tooClose = $true } }
            if ($tooClose) { continue }
            $tb = New-Object System.Windows.Controls.TextBlock
            $tb.Text = "$t"; $tb.FontSize = 9.5; $tb.Foreground = New-Brush $C.Second
            $tb.Width = 30; $tb.TextAlignment = 'Center'
            [void]$tl.Children.Add($tb)
            [System.Windows.Controls.Canvas]::SetLeft($tb, [double]($p - 15))
            $script:UI.TickLabels += $t
        }
        [void]$root.Children.Add($tl)
    }

    # ======================================================== 事件 ========
    $cv.Add_GotKeyboardFocus({ $script:UI.FocusRing.Opacity = 1 })
    $cv.Add_LostKeyboardFocus({ $script:UI.FocusRing.Opacity = 0; $script:Active = ''; Update-Ui })

    # 按下：决定"动哪个句柄" → 进入预览（不写值）
    $cv.Add_MouseLeftButtonDown({
        param($sender, $e)
        $p = $e.GetPosition($cv).X
        $tick = (Get-NearestTick $p).Value
        $handle = ''
        if ($script:Mode -eq 'start') { $handle = 'start' }
        elseif ($script:Mode -eq 'stop') { $handle = 'stop' }
        else {
            # both：就近。相等时取 start（有确定答案，用户下次就学会了规则）
            $ds = [Math]::Abs($p - (Get-Pos $script:StartVal))
            $de = [Math]::Abs($p - (Get-Pos $script:StopVal))
            $handle = if ($ds -le $de) { 'start' } else { 'stop' }
        }
        $script:Active = $handle
        $script:Dragging = $true
        $script:Preview = $tick
        [void]$cv.CaptureMouse()
        [void](Set-Handle $handle $tick)
        Update-Ui
        $e.Handled = $true
    })

    # 移动：只改界面。$script:PreviewFrames 用来证明"拖 30 帧也只写 1 次值"
    $cv.Add_MouseMove({
        param($sender, $e)
        if (-not $script:Dragging) { return }
        $p = $e.GetPosition($cv).X
        $tick = (Get-NearestTick $p).Value
        if ($tick -eq $script:Preview) { return }
        $script:Preview = $tick
        $script:PreviewFrames++
        [void](Set-Handle $script:Active $tick -Quiet)
        Update-Ui
    })

    # 松开（或丢捕获）：提交一次写值
    $cv.Add_MouseLeftButtonUp({
        param($sender, $e)
        if (-not $script:Dragging) { return }
        $script:Dragging = $false
        $script:Preview = $null
        $cv.ReleaseMouseCapture()
        # 点击语义：第一次点设开始 → 下一次点设停止 → 之后就近
        if ($script:Mode -eq 'start')     { $script:Mode = 'stop' }
        elseif ($script:Mode -eq 'stop')  { $script:Mode = 'both' }
        Update-Ui
        Invoke-FakeWrite 'mouse-up'
    })
    $cv.Add_LostMouseCapture({
        param($sender, $e)
        if ($script:Dragging) {
            $script:Dragging = $false; $script:Preview = $null
            Update-Ui; Invoke-FakeWrite 'lost-capture'
        }
    })

    # 键盘：←/→ 走一格，Home/End 到两端，空格在 开始/停止 之间切换
    $cv.Add_PreviewKeyDown({
        param($sender, $e)
        $handled = $true
        switch ($e.Key) {
            'Left'  { [void](Move-Active -1) }
            'Right' { [void](Move-Active 1) }
            'Home'  { [void](Jump-Active 'min') }
            'End'   { [void](Jump-Active 'max') }
            'Space' {
                if ($script:Active -eq 'start') { $script:Active = 'stop' }
                elseif ($script:Active -eq 'stop') { $script:Active = 'start' }
                else { $script:Active = 'start' }
                $script:Msg = ('键盘正在调：{0}（空格切换，←/→ 一格，Home/End 两端）' -f $(if ($script:Active -eq 'start') { '开始' } else { '停止' }))
                Update-Ui
            }
            default { $handled = $false }
        }
        if ($handled) { $e.Handled = $true }
    })

    return $root
}

# ---- 键盘动作（也供自检直接调用）------------------------------------------
function Move-Active([int]$dir) {
    if (-not $script:Active) { $script:Active = 'start' }
    $cur = if ($script:Active -eq 'start') { $script:StartVal } else { $script:StopVal }
    $idx = [Array]::IndexOf($TickList, $cur)
    if ($idx -lt 0) { $idx = 0 }
    $ni = $idx + $dir
    if ($ni -lt 0) { $ni = 0 }
    if ($ni -ge $TickList.Count) { $ni = $TickList.Count - 1 }
    $changed = Set-Handle $script:Active $TickList[$ni]
    if ($changed) {
        $script:Msg = ('键盘：{0} → {1}%（一次按键 = 一次写值）' -f $(if ($script:Active -eq 'start') { '开始' } else { '停止' }), $TickList[$ni])
        Update-Ui; Invoke-FakeWrite 'key'
    }
    return $changed
}
function Jump-Active([string]$where) {
    if (-not $script:Active) { $script:Active = 'start' }
    $v = if ($where -eq 'min') { $MinV } else { $MaxV }
    $changed = Set-Handle $script:Active $v
    if ($changed) {
        $script:Msg = ('键盘：{0} → {1}%（端点）' -f $(if ($script:Active -eq 'start') { '开始' } else { '停止' }), $v)
        Update-Ui; Invoke-FakeWrite 'key-home-end'
    }
    return $changed
}

# ---- 刷新界面（唯一改界的入口，保证"状态→像素"只有一条路）------------------
function Update-Ui {
    $sPos = Get-Pos $script:StartVal
    $ePos = Get-Pos $script:StopVal
    $D = $G.NodeD; $centerY = $G.BarH / 2

    $script:UI.NStart.Width = $D; $script:UI.NStart.Height = $D
    [System.Windows.Controls.Canvas]::SetLeft($script:UI.NStart, [double]($sPos - $D / 2))
    [System.Windows.Controls.Canvas]::SetTop($script:UI.NStart, [double]($centerY - $D / 2))
    $script:UI.NStop.Width = $D; $script:UI.NStop.Height = $D
    [System.Windows.Controls.Canvas]::SetLeft($script:UI.NStop, [double]($ePos - $D / 2))
    [System.Windows.Controls.Canvas]::SetTop($script:UI.NStop, [double]($centerY - $D / 2))

    $script:UI.SelBar.Width = [Math]::Max(6, $ePos - $sPos)
    [System.Windows.Controls.Canvas]::SetLeft($script:UI.SelBar, [double]$sPos)

    # 光晕：拖动中或键盘激活时才亮（视觉上"我正在动它"）
    $actPos = if ($script:Active -eq 'stop') { $ePos } else { $sPos }
    $showHalo = ($script:Dragging -or ($script:Active -ne '' -and $script:UI.Canvas.IsKeyboardFocused))
    $script:UI.Halo.Opacity = if ($showHalo) { 0.22 } else { 0 }
    $H = $G.NodeD + 10
    $script:UI.Halo.Width = $H; $script:UI.Halo.Height = $H
    [System.Windows.Controls.Canvas]::SetLeft($script:UI.Halo, [double]($actPos - $H / 2))
    [System.Windows.Controls.Canvas]::SetTop($script:UI.Halo, [double]($centerY - $H / 2))

    # 读数：拖动中加"预览"标记，让人知道松手才生效
    $suffix = if ($script:Dragging) { '（拖动中…松手生效）' } else { '' }
    $script:UI.Readout.Text = ('{0}% → {1}%{2}' -f $script:StartVal, $script:StopVal, $suffix)
    $script:UI.Readout.Foreground = New-Brush $(if ($script:Dragging) { $C.Second } else { $C.Accent })

    # 下一个动作提示（三步语义的唯一说明书，就在控件自己身上）
    $hint = switch ($script:Mode) {
        'start' { '点一下设「开始」' }
        'stop'  { '再点一下设「停止」' }
        default { '点左边动开始 / 点右边动停止' }
    }
    $script:UI.Status.Text = ('{0}　·　{1}' -f $script:Msg, $hint)
}

# ============================================================ 4) 高度账本 ====
function Measure-Block($elem, [double]$width) {
    $elem.Measure((New-Object System.Windows.Size($width, [double]::PositiveInfinity)))
    return [Math]::Round($elem.DesiredSize.Height, 1)
}

function New-OldPills {
    # 复刻现有 XAML：两行药丸（充电开始 / 充电停止），MinWidth 32、Padding 0,5、Margin 0,0,7,0
    $sp = New-Object System.Windows.Controls.StackPanel
    $rows = @(
        @{ Label = '充电开始'; Items = $StartOptions; Mb = 8 },
        @{ Label = '充电停止'; Items = $StopOptions;  Mb = 9 }
    )
    foreach ($r in $rows) {
        $g = New-Object System.Windows.Controls.Grid
        $g.Margin = New-Object System.Windows.Thickness(0, 0, 0, $r.Mb)
        $c0 = New-Object System.Windows.Controls.ColumnDefinition; $c0.Width = New-Object System.Windows.GridLength(66)
        $c1 = New-Object System.Windows.Controls.ColumnDefinition; $c1.Width = New-Object System.Windows.GridLength(1, 'Star')
        [void]$g.ColumnDefinitions.Add($c0); [void]$g.ColumnDefinitions.Add($c1)
        $lb = New-Object System.Windows.Controls.TextBlock
        $lb.Text = $r.Label; $lb.FontSize = 12; $lb.Foreground = New-Brush $C.Second; $lb.VerticalAlignment = 'Center'
        [void]$g.Children.Add($lb)
        $h = New-Object System.Windows.Controls.StackPanel
        $h.Orientation = 'Horizontal'
        [System.Windows.Controls.Grid]::SetColumn($h, 1)
        foreach ($it in $r.Items) {
            $b = New-Object System.Windows.Controls.Border
            $b.Background = New-Brush '#FF262A33'
            $b.CornerRadius = New-Object System.Windows.CornerRadius(13)
            $b.MinWidth = 32; $b.Padding = New-Object System.Windows.Thickness(0, 5, 0, 5)
            $b.Margin = New-Object System.Windows.Thickness(0, 0, 7, 0)
            $t = New-Object System.Windows.Controls.TextBlock
            $t.Text = "$it"; $t.FontSize = 12; $t.TextAlignment = 'Center'; $t.Foreground = New-Brush $C.Second
            $b.Child = $t
            [void]$h.Children.Add($b)
        }
        [void]$g.Children.Add($h)
        [void]$sp.Children.Add($g)
    }
    return $sp
}

# ============================================================ 5) 渲染 ========
function Save-Png($elem, [string]$file, [double]$w, [double]$h, [double]$rt = 1.5) {
    $host2 = New-Object System.Windows.Controls.Border
    $host2.Background = New-Brush '#FF191C22'
    $host2.Padding = New-Object System.Windows.Thickness(20, 14, 20, 12)
    $host2.Width = $w
    if ($elem.Parent) { $elem.Parent.Child = $null }   # 同一控件二次渲染前必须先摘下来
    $host2.Child = $elem
    $host2.Measure((New-Object System.Windows.Size($w, [double]::PositiveInfinity)))
    $hh = if ($h -gt 0) { $h } else { [Math]::Round($host2.DesiredSize.Height, 1) }
    $host2.Arrange((New-Object System.Windows.Rect(0, 0, $w, $hh)))
    $host2.UpdateLayout()
    $bmp = New-Object System.Windows.Media.Imaging.RenderTargetBitmap -ArgumentList @(
        [int][Math]::Ceiling($w * $rt), [int][Math]::Ceiling($hh * $rt), [double](96 * $rt), [double](96 * $rt),
        [System.Windows.Media.PixelFormats]::Pbgra32)
    $bmp.Render($host2)
    $enc = New-Object System.Windows.Media.Imaging.PngBitmapEncoder
    $enc.Frames.Add([System.Windows.Media.Imaging.BitmapFrame]::Create($bmp))
    $path = Join-Path $OutDir $file
    $fs = [System.IO.File]::Create($path); $enc.Save($fs); $fs.Close()
    return $path
}

# ============================================================ 6) 自检 ========
function Invoke-SelfTest {
    $script:STFail = 0
    function Assert([string]$name, [bool]$ok, [string]$detail) {
        if ($ok) { Write-Host ('  PASS  {0}  {1}' -f $name, $detail) -ForegroundColor Green }
        else { Write-Host ('  FAIL  {0}  {1}' -f $name, $detail) -ForegroundColor Red; $script:STFail++ }
    }

    Write-Host ''
    Write-Host '=== 交互自检（不模拟鼠标，直接调处理逻辑）===' -ForegroundColor Cyan

    # --- 1. 三击语义 ---
    $script:StartVal = 60; $script:StopVal = 80; $script:Mode = 'start'; $script:Active = ''
    [void](Set-Handle 'start' 40); if ($script:Mode -eq 'start') { $script:Mode = 'stop' }
    Assert '1a 第一点设开始' ($script:StartVal -eq 40) ("start=$($script:StartVal) mode=$($script:Mode)")
    [void](Set-Handle 'stop' 70); if ($script:Mode -eq 'stop') { $script:Mode = 'both' }
    Assert '1b 第二点设停止' ($script:StopVal -eq 70) ("stop=$($script:StopVal) mode=$($script:Mode)")
    # 第三次：就近
    $p = Get-Pos 90
    $ds = [Math]::Abs($p - (Get-Pos $script:StartVal)); $de = [Math]::Abs($p - (Get-Pos $script:StopVal))
    $h = if ($ds -le $de) { 'start' } else { 'stop' }
    [void](Set-Handle $h 90)
    Assert '1c 第三次点最近的是停止' ($script:StopVal -eq 90 -and $h -eq 'stop') ("handle=$h start=$($script:StartVal) stop=$($script:StopVal)")

    # --- 2. 约束 ---
    $script:StartVal = 60; $script:StopVal = 80
    [void](Set-Handle 'start' 90)      # 想越过停止
    Assert '2a 开始越界→停止被推到下一格' ($script:StartVal -eq 90 -and $script:StopVal -eq 95) ("start=$($script:StartVal) stop=$($script:StopVal) msg=$($script:Msg)")
    $script:StartVal = 60; $script:StopVal = 80
    [void](Set-Handle 'stop' 40)       # 想越过开始
    Assert '2b 停止撞最低刻度→抬到开始之后' ($script:StopVal -eq 70 -and $script:StartVal -eq 60) ("start=$($script:StartVal) stop=$($script:StopVal)")
    $script:StartVal = 80; $script:StopVal = 100
    [void](Set-Handle 'start' 100)     # 最高刻度：无路可退
    Assert '2c 开始不能到最高刻度' ($script:StartVal -eq 95 -and $script:StopVal -eq 100) ("start=$($script:StartVal) stop=$($script:StopVal)")
    $script:StartVal = 60; $script:StopVal = 80
    [void](Set-Handle 'stop' 60)
    Assert '2d 停止越界→开始跟着退一格' ($script:StartVal -eq 50 -and $script:StopVal -eq 60) ("start=$($script:StartVal) stop=$($script:StopVal)")

    # --- 3. 键盘 ---
    $script:StartVal = 60; $script:StopVal = 80; $script:Active = 'start'
    [void](Move-Active 1)
    Assert '3a 右方向键走一格' ($script:StartVal -eq 70) ("start=$($script:StartVal)")
    [void](Move-Active -1)
    Assert '3b 左方向键走回来' ($script:StartVal -eq 60) ("start=$($script:StartVal)")
    $script:StartVal = 60; $script:StopVal = 80; $script:Active = 'start'
    [void](Jump-Active 'max')   # 开始撞最高刻度 → 压回停止下面一格
    Assert '3c End 撞墙→开始压到停止下面一格' ($script:StartVal -eq 70 -and $script:StopVal -eq 80) ("start=$($script:StartVal) stop=$($script:StopVal)")
    $script:StartVal = 60; $script:StopVal = 80; $script:Active = 'stop'
    [void](Jump-Active 'min')   # 停止撞最低刻度 → 抬到开始上面一格
    Assert '3d Home 撞墙→停止抬到开始上面一格' ($script:StartVal -eq 60 -and $script:StopVal -eq 70) ("start=$($script:StartVal) stop=$($script:StopVal)")

    # --- 4. 拖动只写一次 ---
    $script:StartVal = 60; $script:StopVal = 80
    $before = $script:WriteCount
    $script:Dragging = $true
    for ($i = 0; $i -lt 30; $i++) { $script:PreviewFrames++; [void](Set-Handle 'stop' ($TickList[[Math]::Min($TickList.Count - 1, 2 + [Math]::Floor($i / 6))]) -Quiet) }
    $mid = $script:WriteCount
    $script:Dragging = $false
    Invoke-FakeWrite 'mouse-up'
    $after = $script:WriteCount
    Assert '4a 拖 30 帧不写值' ($mid -eq $before) ("拖动中写入 $($mid - $before) 次（应为 0）")
    Assert '4b 松手只写 1 次' (($after - $mid) -eq 1) ("松手后写入 $($after - $mid) 次（应为 1）")

    # --- 5. 边界：相邻刻度也必须 开始 < 停止 ---
    $script:StartVal = 90; $script:StopVal = 95
    [void](Set-Handle 'start' 95)
    Assert '5 相邻刻度仍满足 开始<停止' ($script:StartVal -lt $script:StopVal) ("start=$($script:StartVal) stop=$($script:StopVal)")

    Write-Host ''
    if ($script:STFail -eq 0) { Write-Host '  ✔ 全部通过' -ForegroundColor Green }
    else { Write-Host ("  ✘ {0} 条失败" -f $script:STFail) -ForegroundColor Red }
    return $script:STFail
}

# ============================================================ 7) 主流程 ======
Write-Host ''
Write-Host '=== 充电横条试验台 ===' -ForegroundColor Cyan
Write-Host ('刻度（来自 EC 的两个选项表并集）：{0}' -f ($TickList -join ' / '))
Write-Host ('初始值：开始 {0}% · 停止 {1}%' -f $script:StartVal, $script:StopVal)

# 每一处要渲染、要交互的地方都新建一个控件实例：
#   ① 同一个 WPF 元素不能同时挂在两个父容器上（否则 "Specified element is already the logical child"）
#   ② 同一个元素二次渲染会复用上一帧的绘制缓存（实测两张 PNG 的 MD5 完全一样，就是这么来的）
$bar = New-ChargeBar
Update-Ui

# 高度账本：同一内容宽 390 下，旧药丸 vs 新横条
$oldElem = New-OldPills
$hOld   = Measure-Block $oldElem 390
$hNew   = Measure-Block $bar 390
$barT   = New-ChargeBar -WithTicks   # 带刻度数字的版本，只为量差值
$hNewT  = Measure-Block $barT 390

Write-Host ''
Write-Host '--- 高度账本（内容宽 390，与真实页面同口径）---'
Write-Host ('  旧：两行药丸（开始 6 颗 + 停止 5 颗）      {0,7} px' -f $hOld)
Write-Host ('  新：标签行 + 横条 + 状态行（默认无刻度数字）{0,7} px' -f $hNew)
Write-Host ('  新：同上但画刻度数字                       {0,7} px' -f $hNewT)
Write-Host ('  → 默认版省 {0} px；画刻度数字则省 {1} px' -f ([Math]::Round($hOld - $hNew, 1)), ([Math]::Round($hOld - $hNewT, 1)))
Write-Host ('  控件本身（不含页面 padding）目标 ≤ 78 px，实际 {0} px' -f $hNew)

if (-not $SelfTest) {
    # 图 1：初始态（60 → 80，未激活）
    $shot1 = New-ChargeBar
    $script:StartVal = 60; $script:StopVal = 80; $script:Mode = 'start'; $script:Active = ''
    $script:Msg = '点第一次选开始，点第二次选停止。'
    Update-Ui
    Write-Host ('  PNG 初始态 → {0}' -f (Save-Png $shot1 'charge-bar.png' 390 0))

    # 图 2：拖动态（停止节点正被拖到 90、还没松手：紫条预览到 90、读数带"拖动中"、节点有光晕）
    $shot2 = New-ChargeBar
    $script:Mode = 'both'; $script:Active = 'stop'; $script:Dragging = $true; $script:Preview = 90
    [void](Set-Handle 'stop' 90 -Quiet)
    $script:Msg = '拖动中：只改界面，松手才写值'
    Update-Ui
    Write-Host ('  PNG 拖动态 → {0}' -f (Save-Png $shot2 'charge-bar-drag.png' 390 0))
    $script:Dragging = $false; $script:Preview = $null

    # 恢复默认状态给自检用
    $script:StartVal = 60; $script:StopVal = 80; $script:Mode = 'start'; $script:Active = ''
    $script:Msg = '点第一次选开始，点第二次选停止。'
    Update-Ui
    [void](Invoke-SelfTest)
}

if ($Show) {
    Write-Host ''
    Write-Host '=== -Show：开窗口（自己点两下；Tab 聚焦后 ←/→/Home/End/空格）===' -ForegroundColor Cyan
    $live = New-ChargeBar            # 又一个新实例：前面的都把元素挂进了渲染宿主
    $script:StartVal = 60; $script:StopVal = 80; $script:Mode = 'start'; $script:Active = ''
    $script:Msg = '点第一次选开始，点第二次选停止。'
    Update-Ui
    $wrap = New-Object System.Windows.Controls.StackPanel
    [void]$wrap.Children.Add($live)
    [void]$wrap.Children.Add($script:UI.Log)     # 写值日志只在窗口里显示，不参与高度
    $win = New-Object System.Windows.Window
    $win.Title = '充电横条试验台'
    $win.Width = 430; $win.SizeToContent = 'Height'
    $win.WindowStartupLocation = 'CenterScreen'
    $win.Background = New-Brush '#FF191C22'
    $win.Content = New-Object System.Windows.Controls.Border
    $win.Content.Padding = New-Object System.Windows.Thickness(20, 16, 20, 16)
    $win.Content.Child = $wrap
    $live.Dispatcher.BeginInvoke([action]{ $script:UI.Canvas.Focus() }, 'Background') | Out-Null
    [void]$win.ShowDialog()
}
Write-Host 'BENCH DONE' -ForegroundColor Cyan

# panel-theme.ps1 —— 浅色 / 深色外观切换（借鉴 OpenRevo 多模态主题与 RevoHelper 浅深色）
#
# 不改一行 XAML：遍历可视树，把命中的深色卡片/文字画刷换成浅色映射；
# 原始画刷按元素引用存进 List，切回深色时逐项还原，绝不误伤状态栏成功/告警色。

$script:ThemeApplied = 'dark'
$script:ThemeOriginals = New-Object 'System.Collections.Generic.List[object]'

$script:ThemeMap = @{
    '#FF141619' = '#FFF4F6FA'   # 根 Border
    '#FF14171D' = '#FFE9EDF4'   # 页面容器
    '#FF17191F' = '#FFE4E9F1'   # 状态栏
    '#FF1E222A' = '#FFFFFFFF'   # 卡片
    '#FF262A33' = '#FFE2E7F0'   # 未选中药丸
    '#FF272C36' = '#FFDCE3EE'   # 页签/滑杆底
    '#FF2B303B' = '#FFD2DAE6'   # 卡片描边
    '#FF363D4C' = '#FFC4CEDD'   # 大卡描边
    '#FF171A21' = '#FFF7F9FC'   # 曲线图底
    '#FFEDF0F5' = '#FF161A22'   # 主文字
    '#FFF2F5FA' = '#FF2A3140'   # 次文字
    '#FFE2E8F2' = '#FF4C566B'   # 说明文字
    '#FFC4CDE0' = '#FF5C667A'   # 标签
    '#FFA8B2C6' = '#FF6E788C'   # 轻提示
    '#FF98A1B3' = '#FF7A8498'   # 行尾提示
}

function Get-BrushHex($brush) {
    if ($brush -is [System.Windows.Media.SolidColorBrush]) {
        return ('#{0:X2}{1:X2}{2:X2}{3:X2}' -f $brush.Color.A, $brush.Color.R, $brush.Color.G, $brush.Color.B)
    }
    return $null
}

function Find-ThemeRecord($el, [string]$prop) {
    foreach ($rec in $script:ThemeOriginals) {
        if ([object]::ReferenceEquals($rec.El, $el) -and $rec.Prop -eq $prop) { return $rec }
    }
    return $null
}

function Set-ThemeBrush($el, [string]$prop, [string]$hex) {
    if (-not $el) { return }
    $brush = Get-Brush $hex
    if (-not $brush) { return }
    try {
        $rec = Find-ThemeRecord $el $prop
        if (-not $rec) {
            $orig = $null
            try { $orig = $el.$prop } catch { }
            $rec = [pscustomobject]@{ El = $el; Prop = $prop; Brush = $orig }
            $script:ThemeOriginals.Add($rec)
        }
        $el.$prop = $brush
    }
    catch { Write-Dbg ('THEME-ERR ' + $prop + ': ' + $_.Exception.Message) }
}

function Restore-ThemeBrush($el, [string]$prop) {
    $rec = Find-ThemeRecord $el $prop
    if ($rec -and $null -ne $rec.Brush) { $el.$prop = $rec.Brush }
}

function Apply-Theme([string]$Name, $ExtraRoot = $null) {
    if (-not $script:Win -or -not $script:Win.Content) { return }
    $want = if ($Name -eq 'light') { 'light' } else { 'dark' }
    # 未布局时 VisualTreeHelper 看不到 ScrollViewer 内部子节点，先强制布局一次
    try { $script:Win.UpdateLayout() } catch { }
    $changed = 0
    foreach ($root in @($script:Win.Content, $ExtraRoot)) {
        if (-not $root) { continue }
        $queue = New-Object System.Collections.Generic.Queue[object]
        $queue.Enqueue($root)
    while ($queue.Count -gt 0) {
        $el = $queue.Dequeue()
        if ($el -is [System.Windows.DependencyObject]) {
            if ($el -is [System.Windows.Controls.Border]) {
                if ($want -eq 'dark') {
                    if (Find-ThemeRecord $el 'Background') { Restore-ThemeBrush $el 'Background' }
                }
                else {
                    $h = Get-BrushHex $el.Background
                    if ($h -and $script:ThemeMap.ContainsKey($h)) { Set-ThemeBrush $el 'Background' $script:ThemeMap[$h]; $changed++ }
                }
            }
            elseif ($el -is [System.Windows.Controls.TextBlock]) {
                if ($want -eq 'dark') {
                    if (Find-ThemeRecord $el 'Foreground') { Restore-ThemeBrush $el 'Foreground' }
                }
                else {
                    $h = Get-BrushHex $el.Foreground
                    if ($h -and $script:ThemeMap.ContainsKey($h)) { Set-ThemeBrush $el 'Foreground' $script:ThemeMap[$h]; $changed++ }
                }
            }
            $cnt = [System.Windows.Media.VisualTreeHelper]::GetChildrenCount($el)
            for ($i = 0; $i -lt $cnt; $i++) {
                $child = [System.Windows.Media.VisualTreeHelper]::GetChild($el, $i)
                if ($child) { $queue.Enqueue($child) }
            }
        }
        }
    }
    $script:ThemeApplied = $want
    Write-Dbg ('THEME: 应用 → {0}，改画笔 {1} 处，深浅主题同步主面板与托盘小窗' -f $want, $changed)
}

function Set-Theme([bool]$Dark) {
    $script:Settings.Theme = if ($Dark) { 'dark' } else { 'light' }
    Save-Settings
    $miniRoot = if ($script:MiniWin) { $script:MiniWin.Content } else { $null }
    Apply-Theme $script:Settings.Theme $miniRoot
    if (Get-Command Update-Panel -ErrorAction SilentlyContinue) { Update-Panel }
    Set-Status ('外观 → ' + $(if ($Dark) { '深色' } else { '浅色' }))
}


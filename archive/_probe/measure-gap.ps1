# measure-gap.ps1 — 用离屏渲染图量"每页底部到底空了多少像素"
# 为什么不用探针的 DesiredSize：那玩意比真实渲染高估 40px 左右（宽度/换行口径不同），
# 探针说"用得满满"的页在真机图上仍空一大块。像素不会撒谎。
Add-Type -AssemblyName System.Drawing
$dir = 'C:\Users\yeguang\DSH\ClevoHelper\_probe\r12'
$files = Get-ChildItem $dir -Filter 'p*-*.png' | Sort-Object Name
# 页框：逻辑高 480 → 设备像素 720；窗口顶部到页框顶为 128 设备像素（标题栏 + 页签）
$frameTop = 128
$frameH = 720
$frameBottom = $frameTop + $frameH

foreach ($f in $files) {
    $bmp = [System.Drawing.Bitmap]::FromFile($f.FullName)
    try {
        # 页面底色：取页框内靠下、左右居中的一块空白区域的众数
        $bg = $bmp.GetPixel(60, $frameBottom - 8)
        # 从页框底部往上扫，找第一行"有内容"的行
        $lastContent = -1
        for ($y = $frameBottom - 4; $y -gt $frameTop; $y--) {
            $hit = $false
            for ($x = 40; $x -lt ($bmp.Width - 40); $x += 3) {
                $p = $bmp.GetPixel($x, $y)
                $d = [Math]::Abs($p.R - $bg.R) + [Math]::Abs($p.G - $bg.G) + [Math]::Abs($p.B - $bg.B)
                if ($d -gt 18) { $hit = $true; break }
            }
            if ($hit) { $lastContent = $y; break }
        }
        $gapDev = $frameBottom - $lastContent
        $gapLog = [Math]::Round($gapDev / 1.5, 1)
        $usedLog = [Math]::Round(($lastContent - $frameTop) / 1.5, 1)
        '{0,-16} 内容底 y={1,4}  已用 {2,6} px  底部空白 {3,6} px   {4}' -f `
            $f.Name, $lastContent, $usedLog, $gapLog, $(if ($gapLog -gt 40) { '← 空' } elseif ($gapLog -lt 0) { '← 溢出被裁' } else { '' })
    }
    finally { $bmp.Dispose() }
}
'（页框内可用高 = 480 - 14 - 12 = 454 逻辑 px；空白 > 40 就算"空"，< 0 表示内容超出被裁）'
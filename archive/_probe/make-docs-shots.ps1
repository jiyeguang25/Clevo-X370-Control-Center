# 把 r10 的七张真机截图放进仓库 docs\，顺手把隐私信息打码
#   序列号（设备页）、邮箱（关于页）—— 其它内容（型号/BIOS/系统版本/磁盘/路径）都已经是缩写或非个人化，
#   系统页的路径本来就是 ..\AppData\Local\... 形式，不含用户名。
Add-Type -AssemblyName System.Drawing

$src = 'C:\Users\yeguang\DSH\_probe\r10'
$dst = 'C:\Users\yeguang\DSH\ClevoHelper\docs'
$card = [System.Drawing.Color]::FromArgb(255, 0x1E, 0x22, 0x2A)   # 卡片底色，打完码看不出接缝
$ink = [System.Drawing.Color]::FromArgb(255, 0x8A, 0x93, 0xA6)

$map = @(
    @{ In = 'p1-overview.png'; Out = 'panel-overview.png'; Masks = @() },
    @{ In = 'p2-perf.png';     Out = 'panel-perf.png';     Masks = @() },
    @{ In = 'p3-led.png';      Out = 'panel-led.png';      Masks = @() },
    @{ In = 'p4-batt.png';     Out = 'panel-batt.png';     Masks = @() },
    @{ In = 'p5-dev.png';      Out = 'panel-dev.png';      Masks = @(@{ X = 176; Y = 653; W = 236; H = 33 }) },
    @{ In = 'p6-sys.png';      Out = 'panel-sys.png';      Masks = @() },
    @{ In = 'p7-about.png';    Out = 'panel-about.png';    Masks = @(@{ X = 244; Y = 242; W = 218; H = 32 }) }
)

foreach ($m in $map) {
    $inPath = Join-Path $src $m.In
    $outPath = Join-Path $dst $m.Out
    $img = [System.Drawing.Image]::FromFile($inPath)
    $bmp = New-Object System.Drawing.Bitmap($img.Width, $img.Height)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.DrawImage($img, 0, 0, $img.Width, $img.Height)

    foreach ($r in $m.Masks) {
        $rect = New-Object System.Drawing.Rectangle($r.X, $r.Y, $r.W, $r.H)
        $path = New-Object System.Drawing.Drawing2D.GraphicsPath
        $rad = 5
        $path.AddArc($rect.X, $rect.Y, $rad * 2, $rad * 2, 180, 90)
        $path.AddArc($rect.Right - $rad * 2, $rect.Y, $rad * 2, $rad * 2, 270, 90)
        $path.AddArc($rect.Right - $rad * 2, $rect.Bottom - $rad * 2, $rad * 2, $rad * 2, 0, 90)
        $path.AddArc($rect.X, $rect.Bottom - $rad * 2, $rad * 2, $rad * 2, 90, 90)
        $path.CloseFigure()
        $brush = New-Object System.Drawing.SolidBrush($card)
        $g.FillPath($brush, $path)
        $brush.Dispose(); $path.Dispose()

        $f = New-Object System.Drawing.Font('Segoe UI', 10, [System.Drawing.FontStyle]::Regular)
        $ib = New-Object System.Drawing.SolidBrush($ink)
        $sf = New-Object System.Drawing.StringFormat
        $sf.Alignment = 'Center'; $sf.LineAlignment = 'Center'
        $rf = New-Object System.Drawing.RectangleF(('' + $r.X), ('' + $r.Y), ('' + $r.W), ('' + $r.H))
        $g.DrawString('已隐去', $f, $ib, $rf, $sf)
        $ib.Dispose(); $f.Dispose(); $sf.Dispose()
    }

    $g.Dispose()
    $bmp.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    $img.Dispose()
    '{0} -> {1}  {2:N0} B  打码 {3} 处' -f $m.In, $m.Out, (Get-Item $outPath).Length, $m.Masks.Count
}

'=== 删掉旧版（5 页签时代）的截图 ==='
$old = @('panel-state.png', 'panel-kb.png', 'panel-kb-breath.png', 'panel-kb-cycle.png', 'panel-kb-off.png', 'panel-kb-wave.png', 'panel-misc.png')
foreach ($o in $old) {
    $p = Join-Path $dst $o
    if (Test-Path $p) { Remove-Item $p -Force; '删除 ' + $o }
}
'=== docs 目录现状 ==='
Get-ChildItem $dst -File | ForEach-Object { '{0,-22} {1,9:N0} B' -f $_.Name, $_.Length }

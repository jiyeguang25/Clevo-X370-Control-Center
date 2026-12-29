# 第十三轮：视觉 token 统一（颜色对比度 / 卡片描边 / 圆角）
# 依据：UI Designer 的 WCAG 实测——#FF5A6273 对比度 2.72:1、#FF6B7385 3.51:1（AA 要 4.5）；
# 卡片底与页底只差 1.023:1（人眼阈值 1.05），所以"看不出卡片"。先提亮文字、拉开底色、加 1px 描边。
$ErrorActionPreference = 'Stop'
$files = @(
    'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1',
    'C:\Users\yeguang\DSH\ClevoHelper\src\panel-paint.ps1'
)
# 顺序有意义：先插描边（用旧 token 定位），再换色
$swaps = [ordered]@{
    '#FF5A6273' = '#FF8A93A6'   # hint 文字：2.72 -> 5.17
    '#FF6B7385' = '#FF98A1B3'   # 标签灰：3.51 -> 6.14
    '#FF7C8598' = '#FF8A93A6'   # 11px 卡标题：4.30 -> 5.17
    '#FF191C22' = '#FF17191F'   # 页底：与卡底拉开
    '#FF1B1E25' = '#FF1E222A'   # 卡底
    '#FF262A33' = '#FF272C36'   # 控件底/药丸
}
foreach ($f in $files) {
    $bak = $f + '.bak-r13'
    if (-not (Test-Path $bak)) { Copy-Item $f $bak }
    $lines = [System.IO.File]::ReadAllLines($f, [System.Text.Encoding]::UTF8)
    $added = 0; $radius = 0
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $L = $lines[$i]
        if ($L.Contains('Background="#FF1B1E25"') -and -not $L.Contains('BorderBrush')) {
            $L = $L.Replace('Background="#FF1B1E25"', 'Background="#FF1B1E25" BorderBrush="#FF2B303B" BorderThickness="1"')
            $added++
        }
        if ($L.Contains('Background="#FF1B1E25"') -and $L.Contains('CornerRadius="12"')) {
            $L = $L.Replace('CornerRadius="12"', 'CornerRadius="10"')
            $radius++
        }
        $lines[$i] = $L
    }
    $t = ($lines -join "`r`n")
    foreach ($k in $swaps.Keys) { $t = $t.Replace($k, $swaps[$k]) }
    # 检查更新那颗按钮是全站唯一 CornerRadius=6，统一成 11
    $six = ([regex]::Matches($t, 'CornerRadius="6"')).Count
    $t = $t.Replace('CornerRadius="6"', 'CornerRadius="11"')
    [System.IO.File]::WriteAllText($f, $t, (New-Object System.Text.UTF8Encoding($true)))
    '{0}: 加描边 {1} 处，卡圆角 12->10 {2} 处，圆角6->11 {3} 处' -f (Split-Path $f -Leaf), $added, $radius, $six
}
Write-Host '--- 复核 ---'
foreach ($f in $files) {
    $t = Get-Content $f -Raw -Encoding UTF8
    $row = [ordered]@{}
    foreach ($k in '#FF5A6273','#FF6B7385','#FF7C8598','#FF1B1E25','#FF191C22','#FF262A33','#FF1E222A','#FF2C303B','#FF8A93A6','#FF98A1B3','#FF17191F','#FF272C36') {
        $row[$k] = ([regex]::Matches($t, [regex]::Escape($k))).Count
    }
    (Split-Path $f -Leaf) + ' -> ' + (($row.Keys | ForEach-Object { "$_=$($row[$_])" }) -join ' ')
}

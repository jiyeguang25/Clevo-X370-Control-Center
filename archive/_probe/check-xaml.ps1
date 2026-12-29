$ErrorActionPreference = 'Stop'
$f = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
$t = [System.IO.File]::ReadAllText($f)
$a = $t.IndexOf('$xaml = @"'); $b = $t.IndexOf("`r`n`"@", $a)
$x = $t.Substring($a + 10, $b - $a - 10)

# 抹掉 $( ... ) 子表达式（括号配平），保留换行以便行号对齐
$sb = New-Object System.Text.StringBuilder; $depth = 0
for ($k = 0; $k -lt $x.Length; $k++) {
    $ch = $x[$k]
    if ($ch -eq '$' -and $k + 1 -lt $x.Length -and $x[$k + 1] -eq '(') { $depth = 1; $k++; continue }
    if ($depth -gt 0) { if ($ch -eq '(') { $depth++ } elseif ($ch -eq ')') { $depth-- }; continue }
    [void]$sb.Append($ch)
}
$clean = $sb.ToString()
$lines = $clean -split "`r?`n"

$stack = New-Object System.Collections.Generic.List[object]
$bad = 0
for ($i = 0; $i -lt $lines.Count; $i++) {
    $line = $lines[$i]
    foreach ($m in [regex]::Matches($line, '<\s*(/?)\s*([A-Za-z][\w\.:]*)')) {
        $close = ($m.Groups[1].Value -eq '/')
        $tag = $m.Groups[2].Value
        $selfEnd = $line.IndexOf('/>', $m.Index) -eq ($m.Index + $m.Length) -or ($line.Substring($m.Index) -match '^<[^>]*/>')
        if ($tag -like 'ColumnDefinition*') { }
        if ($selfEnd -and -not $close) { continue }
        if ($close) {
            if ($stack.Count -eq 0) { '✘ 行{0}：多的 </{1}>' -f ($i + 1), $tag; $bad++; continue }
            $top = $stack[$stack.Count - 1]
            if ($top.Tag -ne $tag) {
                '✘ 行{0}：</{1}> 与栈顶 <{2}>（开在行{3}）不匹配' -f ($i + 1), $tag, $top.Tag, $top.Line
                $bad++
                # 尝试容错：若栈里有同名的就弹到那一层
                for ($s = $stack.Count - 1; $s -ge 0; $s--) { if ($stack[$s].Tag -eq $tag) { $stack.RemoveRange($s, $stack.Count - $s); break } }
            } else { $stack.RemoveAt($stack.Count - 1) }
        } else {
            $stack.Add([pscustomobject]@{ Tag = $tag; Line = ($i + 1) })
        }
    }
}
if ($stack.Count -gt 0) {
    '✘ 文件结束时还有 {0} 个未闭合：' -f $stack.Count
    $stack | ForEach-Object { '   <{0}> 开在行{1}' -f $_.Tag, $_.Line }
    $bad++
}
if ($bad -eq 0) { '✔ 标签结构平衡' } else { '共 {0} 处问题' -f $bad }

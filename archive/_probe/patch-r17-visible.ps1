# patch-r17-visible.ps1 — 修掉截图里看得见的两处真问题 + 让探针别再说谎
# 1) 页签「性能·散热」5 字挤在 59px 药丸里 → 恢复约定的 2 字（该页 = 电源/风扇/曲线 合并而来）
# 2) 性能页提示还在引用已经删掉的「当前生效」卡（死文本）
# 3) 探针 $sample 是旧数据（BhRate 还是 -12.4 W，关于页 hero 四行全 --），渲染图会骗人
$ErrorActionPreference = 'Stop'
$src = 'C:\Users\yeguang\DSH\ClevoHelper\src'

function Get-Text([string]$p) { [System.IO.File]::ReadAllText($p).Replace("`r`n", "`n") }
function Set-Text([string]$p, [string]$t) { [System.IO.File]::WriteAllText($p, $t, (New-Object System.Text.UTF8Encoding($true))) }

# ---------- 1+2：主文件 ----------
$ui = Join-Path $src 'ClevoHelper.ps1'
if (-not (Test-Path ($ui + '.bak-r17'))) { Copy-Item $ui ($ui + '.bak-r17') -Force }
$t = Get-Text $ui

$oldTab = '<TextBlock x:Name="TabBtnPerfT" Text="性能·散热"'
if (-not $t.Contains($oldTab)) { throw '没找到 TabBtnPerfT' }
$t = $t.Replace($oldTab, '<TextBlock x:Name="TabBtnPerfT" Text="散热"')

$oldHint = 'Text="· 「当前生效」里的电源 / 风扇 / 显卡都是回读值，被外部改掉会立刻跟着变。"/>'
if (-not $t.Contains($oldHint)) { throw '没找到 PerfProto 提示文本' }
$t = $t.Replace($oldHint, 'Text="· 电源 / 风扇 / 显卡 / 键盘灯显示的都是硬件回读值，被别处改掉会立刻跟着变。"/>')

# 顺手把早先行号拼接挤成一行的三处还原可读（只改换行，不动内容）
$t = $t.Replace("            </Border>            <TextBlock x:Name=`"PerfProto`"", "            </Border>`n            <TextBlock x:Name=`"PerfProto`"")
$t = $t.Replace('这两行只控制中间两档。"/>                        <TextBlock x:Name="RevertHint"', '这两行只控制中间两档。"/>' + "`n" + '            <TextBlock x:Name="RevertHint"')
$t = $t.Replace("            </StackPanel>           </ScrollViewer>", "            </StackPanel>`n          </ScrollViewer>")

Set-Text $ui $t
'[1] ClevoHelper.ps1：页签 2 字 + 死文本改写 + 三处换行还原'

# ---------- 3：探针示例数据 ----------
$pb = Join-Path $src '_xaml-probe.ps1'
if (-not (Test-Path ($pb + '.bak-r17'))) { Copy-Item $pb ($pb + '.bak-r17') -Force }
$p = Get-Text $pb

if ($p.Contains("'BhRate' = '-12.4 W'")) {
    # 界面上的写法是「放电 12.4 W」，探针也跟着写成一样，否则截图会显示一个界面上根本不存在的负号
    $p = $p.Replace("'BhRate' = '-12.4 W'", "'BhRate' = '放电 12.4 W'")
}
if ($p.Contains("'BhLeft' = '接电源'")) {
    $p = $p.Replace("'BhLeft' = '接电源'", "'BhLeft' = '接电源'; 'AboutName' = '极夜光'; 'AboutTitle' = 'ClevoHelper v1.5'; 'AboutMail' = 'yeguang225@outlook.com'; 'AboutTagline' = '蓝天 Clevo X370SN · G-Helper 风格控制中心（自包含单文件）'")
}
Set-Text $pb $p
'[2] _xaml-probe.ps1：BhRate 改成界面真实写法 + 关于页 hero 四个字段补示例'

'--- 语法检查 ---'
foreach ($f in @($ui, $pb)) {
    $errs = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
    '{0}: 错误 {1}' -f (Split-Path $f -Leaf), ($errs | Measure-Object).Count
    if ($errs) { $errs | Select-Object -First 3 | ForEach-Object { '    ' + $_.Message } }
}
# r22：给「生成 / 删除」这两个文字链加日志 + 可点区域 + 打开兜底
# 背景：用户报「电池报告看不了，点击就关了」。先量过：powercfg 本身 632ms 出 49.6KB 报告，
# 从普通进程 Start-Process 打开也正常（Edge 停住不走）。所以问题只可能出在「面板里那一次点击」，
# 而现有处理器一行日志都不写 —— 出问题就完全瞎。这一版先把可观测性补上，同时把两个已知的
# 脆弱点（TextBlock 无背景、只认系统关联）修掉。
$ErrorActionPreference = 'Stop'
$src = 'C:\Users\yeguang\DSH\ClevoHelper\src\ClevoHelper.ps1'
Copy-Item $src ($src + '.bak-r22') -Force

$t = [System.IO.File]::ReadAllText($src)
$t = $t.Replace("`r`n", "`n")

function Must([string]$hay, [string]$needle, [string]$what) {
    if ($hay.IndexOf($needle) -lt 0) { throw "锚点缺失（$what）：$needle" }
}

# ---- 1) 两个文字链：给一层近透明的背景，让整个字框都能被点到 ----
$oldLink1 = '<TextBlock x:Name="BhReport" Text="生成 ↗" Foreground="#FF57B0FF" FontSize="11" VerticalAlignment="Center" Cursor="Hand"/>'
$newLink1 = '<TextBlock x:Name="BhReport" Text="生成 ↗" Foreground="#FF57B0FF" FontSize="11" VerticalAlignment="Center" Cursor="Hand" Background="#01000000" Padding="4,2"/>'
Must $t $oldLink1 'BhReport'
$t = $t.Replace($oldLink1, $newLink1)

$oldLink2 = '<TextBlock x:Name="BhDel" Text="删除" Foreground="#FFE38A6F" FontSize="11" Margin="9,0,0,0" VerticalAlignment="Center" Cursor="Hand"/>'
$newLink2 = '<TextBlock x:Name="BhDel" Text="删除" Foreground="#FFE38A6F" FontSize="11" Margin="7,0,0,0" VerticalAlignment="Center" Cursor="Hand" Background="#01000000" Padding="4,2"/>'
Must $t $oldLink2 'BhDel'
$t = $t.Replace($oldLink2, $newLink2)

# ---- 2) 生成处理器：全程写日志 + 打开走三级兜底 ----
$oldEvt = @'
$n.BhReport.Add_MouseLeftButtonUp({
    try {
        Set-Status '正在生成电池报告…'
        $r = Update-BatteryReport
        if (-not $r.Ok) { Set-Status ('生成失败：' + $r.Error); return }
        $script:BattHistory = Get-BatteryHistory -Refresh
        Set-Status ('已生成电池报告：' + $r.Path)
        Start-Process -FilePath $r.Path
    } catch { Set-Status ('生成报告出错：' + $_.Exception.Message) }
})
'@
$newEvt = @'
# ---- 「生成报告」：只在用户点了才跑 powercfg（约 0.6 秒），跑完由系统默认程序打开 ----
# 每一步都写日志：以前这里一行日志都没有，用户报「点了就关」时无法判断是没点到、
# 生成失败、还是打开那一步把窗口带走了。日志才是第一手证据，状态栏只显示最后一句。
$n.BhReport.Add_MouseLeftButtonUp({
    $swR = [System.Diagnostics.Stopwatch]::StartNew()
    Write-Dbg 'BHREPORT: click received'
    try {
        Set-Status '正在生成电池报告…'
        $r = Update-BatteryReport
        Write-Dbg ('BHREPORT: generated ok={0} {1:N0}ms path={2} err={3}' -f $r.Ok, $swR.ElapsedMilliseconds, $r.Path, $r.Error)
        if (-not $r.Ok) { Set-Status ('生成失败：' + $r.Error); return }
        $script:BattHistory = Get-BatteryHistory -Refresh
        # 打开：先试系统关联（Edge），失败再试显式 msedge，最后退回资源管理器选中文件。
        # 只认一种方式的话，一旦文件关联被改坏，用户看到的就是「点了没反应」。
        $opened = ''
        try {
            Start-Process -FilePath $r.Path -ErrorAction Stop
            $opened = 'shell'
        } catch {
            Write-Dbg ('BHREPORT: shell open failed -> ' + $_.Exception.Message)
            $edge = Join-Path ${env:ProgramFiles(x86)} 'Microsoft\Edge\Application\msedge.exe'
            if (-not (Test-Path $edge)) { $edge = Join-Path $env:ProgramFiles 'Microsoft\Edge\Application\msedge.exe' }
            try {
                if (Test-Path $edge) {
                    Start-Process -FilePath $edge -ArgumentList @('--new-window', ('file:///' + ($r.Path -replace '\\', '/'))) -ErrorAction Stop
                    $opened = 'msedge'
                } else { throw '找不到 msedge.exe' }
            } catch {
                Write-Dbg ('BHREPORT: msedge open failed -> ' + $_.Exception.Message)
                Start-Process -FilePath 'explorer.exe' -ArgumentList ('/select,"' + $r.Path + '"')
                $opened = 'explorer'
            }
        }
        Write-Dbg ('BHREPORT: opened via ' + $opened)
        Set-Status ('已生成电池报告（{0:N0} ms）：{1}' -f $swR.ElapsedMilliseconds, $r.Path)
    } catch { Write-Dbg ('BHREPORT: FAILED -> ' + $_.Exception.Message); Set-Status ('生成报告出错：' + $_.Exception.Message) }
})
'@
Must $t $oldEvt 'BhReport handler'
$t = $t.Replace($oldEvt, $newEvt)

# ---- 3) 删除处理器：也加日志 ----
$oldDel = @'
$n.BhDel.Add_MouseLeftButtonUp({
    try {
        $rp = Get-BatteryReportPath
        if (-not (Test-Path $rp)) { Set-Status '还没有生成过电池报告'; return }
        Remove-Item $rp -Force -ErrorAction Stop
        Set-Status ('已删除电池报告：' + $rp)
    } catch { Set-Status ('删除失败（可能还开在浏览器里）：' + $_.Exception.Message) }
})
'@
$newDel = @'
$n.BhDel.Add_MouseLeftButtonUp({
    Write-Dbg 'BHDEL: click received'
    try {
        $rp = Get-BatteryReportPath
        if (-not (Test-Path $rp)) { Set-Status '还没有生成过电池报告'; return }
        Remove-Item $rp -Force -ErrorAction Stop
        Write-Dbg ('BHDEL: removed ' + $rp)
        Set-Status ('已删除电池报告：' + $rp)
    } catch { Write-Dbg ('BHDEL: FAILED -> ' + $_.Exception.Message); Set-Status ('删除失败（可能还开在浏览器里）：' + $_.Exception.Message) }
})
'@
Must $t $oldDel 'BhDel handler'
$t = $t.Replace($oldDel, $newDel)

# ---- 4) 删掉原来被替换掉的那条旧注释（避免出现两条同名注释）----
$t = $t.Replace("# ---- 「生成报告」：只在用户点了才跑 powercfg（约 1 秒），跑完由系统默认程序打开 ----`n# ---- 「生成报告」", "# ---- 「生成报告」")

[System.IO.File]::WriteAllText($src, $t.Replace("`n", "`r`n"), (New-Object System.Text.UTF8Encoding($true)))

# ---- 语法检查 ----
$errs = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($src, [ref]$null, [ref]$errs)
if ($errs -and $errs.Count) { "✘ 语法错误 $($errs.Count) 处："; $errs | Select-Object -First 5 | ForEach-Object { '  ' + $_.Message } }
else { '✔ 语法检查通过' }

'--- 核对 ---'
'BHREPORT 日志点: ' + ([regex]::Matches($t, 'BHREPORT:')).Count
'BHDEL 日志点  : ' + ([regex]::Matches($t, 'BHDEL:')).Count
'Background="#01000000" 出现: ' + ([regex]::Matches($t, '#01000000')).Count + ' 次'
"行长: $((Get-Content $src).Count)"

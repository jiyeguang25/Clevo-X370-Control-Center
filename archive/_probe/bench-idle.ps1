# bench-idle.ps1 — 采样器降频 A/B：可见态 vs 托盘态，各测 20 秒的单核占用
# 用法：powershell -NoProfile -ExecutionPolicy Bypass -File bench-idle.ps1
$ErrorActionPreference = 'Stop'
$app = Join-Path $env:LOCALAPPDATA 'ClevoHelper'
$exe = Join-Path $app 'ClevoHelper.exe'
$cfg = Join-Path $app 'settings.json'
$cfgBak = Join-Path $env:TEMP 'settings.bench.bak'

function Get-Hosts {
    Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" |
        Where-Object { $_.CommandLine -and $_.CommandLine -match 'ClevoHelper\.ps1' } |
        ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }
}
function Stop-All {
    $h = Get-Hosts
    if ($h) { $h | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue } }
    Get-Process -Name ClevoHelper -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 1500
}
function Set-Tray([bool]$on) {
    $j = Get-Content $cfg -Raw -Encoding UTF8 | ConvertFrom-Json
    $j.StartToTray = $on
    $j | ConvertTo-Json -Depth 8 | Set-Content $cfg -Encoding UTF8
}
function Measure-Cpu([int]$sec) {
    $h = Get-Hosts
    if (-not $h) { return -1 }
    $t0 = ($h | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
    Start-Sleep -Seconds $sec
    $h2 = Get-Hosts
    if (-not $h2) { return -2 }
    $t1 = ($h2 | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
    $cores = [Environment]::ProcessorCount
    return [Math]::Round(100.0 * ($t1 - $t0) / $sec / $cores, 2)
}
function Get-RateHz {
    $log = Join-Path $app 'artifacts\monitor-debug.log'
    $line = Get-Content $log -Tail 60 | Where-Object { $_ -match 'RATE|RateHz|rate' } | Select-Object -Last 1
    if ($line) { return $line.Trim() } else { return '(日志里没有速率行)' }
}

Copy-Item $cfg $cfgBak -Force
try {
    # ---------- A：可见 ----------
    Stop-All
    Set-Tray $false
    Start-Process $exe
    Start-Sleep -Seconds 12          # 等它启动、注入、首轮采样稳定
    $a = Measure-Cpu 20
    $a1 = [Math]::Round($a * [Environment]::ProcessorCount, 1)
    $okA = [bool](Get-Hosts)
    'A 可见   : 整机 {0}%（折合单核 {1}%）  进程在跑={2}' -f $a, $a1, $okA

    # ---------- B：托盘 ----------
    Stop-All
    Set-Tray $true
    Start-Process $exe
    Start-Sleep -Seconds 12
    $b = Measure-Cpu 20
    $b1 = [Math]::Round($b * [Environment]::ProcessorCount, 1)
    $okB = [bool](Get-Hosts)
    'B 托盘   : 整机 {0}%（折合单核 {1}%）  进程在跑={2}' -f $b, $b1, $okB

    ''
    if ($a -gt 0 -and $b -gt 0) {
        '降幅     : {0:N1}%（{1} → {2}）' -f (100.0 * ($a - $b) / $a), $a, $b
    }
    '日志速率 : ' + (Get-RateHz)
}
finally {
    Stop-All
    Copy-Item $cfgBak $cfg -Force
    'settings.json 已还原'
    Start-Process $exe
    Start-Sleep -Seconds 8
    '面板已按原设置重启，进程数=' + (@(Get-Hosts).Count)
}


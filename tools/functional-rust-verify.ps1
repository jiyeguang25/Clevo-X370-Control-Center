# Rust 真机功能验收：逐项写入 + 读回校验 + 还原初始状态
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$env:PATH='C:\msys64\mingw64\bin;'+$env:PATH
cargo build --release --manifest-path (Join-Path $root 'Cargo.toml') | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'cargo build --release 失败' }
$exe=Join-Path $root 'target\release\clevohelper.exe'
$log=Join-Path $env:TEMP 'clevo-functional.log'
$env:CLEVOHELPER_CLI_OUT=$log
$p=Start-Process -FilePath $exe -ArgumentList '--dump-snapshot' -Wait -PassThru
if ($p.ExitCode -ne 0) { throw '--dump-snapshot 失败' }
Get-Content -LiteralPath $log | Select-Object -Last 1 | Out-Null
$p=Start-Process -FilePath $exe -ArgumentList '--functional-test','--apply' -Wait -PassThru
if ($p.ExitCode -ne 0) { throw '真机功能验收失败' }
Get-Content -LiteralPath $log | ForEach-Object { Write-Host $_ }
Write-Host 'RUST FUNCTIONAL VERIFY PASS'



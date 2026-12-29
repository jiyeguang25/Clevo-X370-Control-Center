# Rust 真机功能验收：逐项写入 + 读回校验 + 还原初始状态
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$env:PATH='C:\msys64\mingw64\bin;'+$env:PATH
cargo build --release --manifest-path (Join-Path $root 'Cargo.toml') | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'cargo build --release 失败' }
$exe=Join-Path $root 'target\release\clevohelper.exe'
& $exe --dump-snapshot | Select-Object -Last 1 | Out-Null
& $exe --functional-test --apply | ForEach-Object { Write-Host $_ }
if ($LASTEXITCODE -ne 0) { throw '真机功能验收失败' }
Write-Host 'RUST FUNCTIONAL VERIFY PASS'

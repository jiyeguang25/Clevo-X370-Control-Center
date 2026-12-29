# Rust Phase 3 验收：release 编译 + 主窗口 3 页 × 3 分段 × 深浅主题 × 100/125/150% DPI 几何断言
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$env:PATH='C:\msys64\mingw64\bin;'+$env:PATH
cargo build --release --manifest-path (Join-Path $root 'Cargo.toml') | Out-Null
$exe=Join-Path $root 'target\release\clevohelper.exe'
$out=Join-Path $root 'artifacts\rust-phase3'
& $exe --mock-stress-main --out $out | Where-Object { $_ -match '^(FAIL|STRESS)' -and $_ -notmatch 'exit=Some' } | ForEach-Object { Write-Host $_ }
if ($LASTEXITCODE -ne 0) { throw 'Rust Phase 3 stress failed' }
$pngs = Get-ChildItem $out -Filter '*.png'
if ($pngs.Count -ne 30) { throw "Expected 30 screenshots, got $($pngs.Count)" }
Write-Host ("EXE size = {0:N0} bytes" -f (Get-Item $exe).Length)
Write-Host 'RUST PHASE3 VERIFY PASS'

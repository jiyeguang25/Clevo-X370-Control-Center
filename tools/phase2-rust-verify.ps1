# Rust Phase 2 验收：release 编译 + 12 组极值截图/几何断言（横竖排 × 深浅 × 100/125/150% DPI）
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$env:PATH='C:\msys64\mingw64\bin;'+$env:PATH
cargo build --release --manifest-path (Join-Path $root 'Cargo.toml') | Out-Null
$exe=Join-Path $root 'target\release\clevohelper.exe'
$out=Join-Path $root 'artifacts\rust-phase2'
& $exe --mock-stress --out $out | Where-Object { $_ -match '^(FAIL|RENDER|STRESS)' } | ForEach-Object { Write-Host $_ }
if ($LASTEXITCODE -ne 0) { throw 'Rust Phase 2 stress failed' }
$pngs = Get-ChildItem $out -Filter '*.png'
if ($pngs.Count -ne 12) { throw "Expected 12 screenshots, got $($pngs.Count)" }
Write-Host ("EXE size = {0:N0} bytes" -f (Get-Item $exe).Length)
Write-Host 'RUST PHASE2 VERIFY PASS'

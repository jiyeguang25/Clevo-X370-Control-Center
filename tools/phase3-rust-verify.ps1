# Rust Phase 3 验收：主窗口 3 页 × 3 分段 × 深浅主题 × 100/125/150% DPI 几何断言
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$env:PATH='C:\msys64\mingw64\bin;'+$env:PATH
cargo build --release --manifest-path (Join-Path $root 'Cargo.toml') | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'cargo build --release 失败' }
$exe=Join-Path $root 'target\release\clevohelper.exe'
$out=Join-Path $root 'artifacts\rust-phase3'
$log=Join-Path $env:TEMP 'clevo-phase3.log'
$env:CLEVOHELPER_CLI_OUT=$log
$p=Start-Process -FilePath $exe -ArgumentList ('--mock-stress-main','--out',$out) -Wait -PassThru
if ($p.ExitCode -ne 0) { throw 'Rust Phase 3 stress failed' }
Get-Content -LiteralPath $log | Where-Object { $_ -match '^(FAIL|STRESS)' -and $_ -notmatch 'exit=Some' } | ForEach-Object { Write-Host $_ }
$pngs = Get-ChildItem $out -Filter '*.png'
if ($pngs.Count -ne 36) { throw "Expected 36 screenshots, got $($pngs.Count)" }
Write-Host ("EXE size = {0:N0} bytes" -f (Get-Item $exe).Length)
Write-Host 'RUST PHASE3 VERIFY PASS'



# Rust Phase 2 验收：release 编译 + 12 组极值截图/几何断言
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$env:PATH='C:\msys64\mingw64\bin;'+$env:PATH
cargo build --release --manifest-path (Join-Path $root 'Cargo.toml') | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'cargo build --release 失败' }
$exe=Join-Path $root 'target\release\clevohelper.exe'
$out=Join-Path $root 'artifacts\rust-phase2'
$log=Join-Path $env:TEMP 'clevo-phase2.log'
$env:CLEVOHELPER_CLI_OUT=$log
$p=Start-Process -FilePath $exe -ArgumentList ('--mock-stress','--out',$out) -Wait -PassThru
if ($p.ExitCode -ne 0) { throw 'Rust Phase 2 stress failed' }
Get-Content -LiteralPath $log | Where-Object { $_ -match '^(FAIL|RENDER|STRESS)' -and $_ -notmatch 'exit=Some' } | ForEach-Object { Write-Host $_ }
$pngs = Get-ChildItem $out -Filter '*.png'
if ($pngs.Count -ne 12) { throw "Expected 12 screenshots, got $($pngs.Count)" }
Write-Host ("EXE size = {0:N0} bytes" -f (Get-Item $exe).Length)
Write-Host 'RUST PHASE2 VERIFY PASS'



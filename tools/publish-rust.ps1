# Rust Phase 4 发布：单文件 EXE（内嵌 InsydeDCHU.dll）+ SHA-256 + 回归验证 + v1.5 回滚备份
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$env:PATH='C:\msys64\mingw64\bin;'+$env:PATH
$dist=Join-Path $root 'dist'
New-Item -ItemType Directory -Path $dist -Force | Out-Null
$backup=Join-Path $dist 'ClevoHelper-v1.5-backup.exe'
$main=Join-Path $dist 'ClevoHelper.exe'
if((Test-Path $main) -and -not (Test-Path $backup)){ Copy-Item $main $backup -Force }
Get-Process ClevoHelper -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
cargo build --release --manifest-path (Join-Path $root 'Cargo.toml') | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'cargo build --release 失败' }
Copy-Item (Join-Path $root 'target\release\clevohelper.exe') $main -Force
$hash=(Get-FileHash $main -Algorithm SHA256).Hash
$backupHash=if(Test-Path $backup){ (Get-FileHash $backup -Algorithm SHA256).Hash } else { '' }
$lines=@("$hash  ClevoHelper.exe")
if($backupHash){ $lines += "$backupHash  ClevoHelper-v1.5-backup.exe" }
$lines | Set-Content (Join-Path $dist 'SHA256SUMS.txt') -Encoding ASCII
Write-Host ("EXE {0:N0} bytes" -f (Get-Item $main).Length)
Write-Host ("SHA256 {0}" -f $hash)
$log=Join-Path $env:TEMP 'clevo-publish.log'
$env:CLEVOHELPER_CLI_OUT=$log
$p=Start-Process -FilePath $main -ArgumentList '--smoke' -Wait -PassThru
if($p.ExitCode -ne 0){ throw '发布 EXE 冒烟失败' }
Get-Content -LiteralPath $log | Where-Object { $_ -match '^(SMOKE|PHASE4|GUARD)' } | ForEach-Object { Write-Host $_ }
$p=Start-Process -FilePath $main -ArgumentList ('--mock-stress-main','--out',(Join-Path $root 'artifacts\rust-phase4')) -Wait -PassThru
if($p.ExitCode -ne 0){ throw '发布 EXE 极值审计失败' }
Get-Content -LiteralPath $log | Where-Object { $_ -match '^(STRESS|FAIL)' -and $_ -notmatch 'exit=Some' } | ForEach-Object { Write-Host $_ }
Write-Host 'RUST PHASE4 RELEASE PASS'




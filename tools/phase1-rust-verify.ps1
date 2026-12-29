# Rust Phase 1 验收：release 编译 + 机型守卫 + 与 PowerShell 基线逐字节比对
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$env:PATH='C:\msys64\mingw64\bin;'+$env:PATH
cargo build --release --manifest-path (Join-Path $root 'Cargo.toml') | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'cargo build --release 失败' }
$exe=Join-Path $root 'target\release\clevohelper.exe'
$log=Join-Path $env:TEMP 'clevo-phase1.log'
$env:CLEVOHELPER_CLI_OUT=$log
$p=Start-Process -FilePath $exe -ArgumentList '--self-test','--readonly' -Wait -PassThru; if($p.ExitCode -ne 0){ throw 'self-test failed' }
if ($p.ExitCode -ne 0) { throw 'Rust Phase 1 self-test failed' }
$out=Get-Content -LiteralPath $log
$out | Where-Object { $_ -match '^(ClevoHelper|GUARD|PASS|FAIL|SELFTEST)' } | ForEach-Object { Write-Host $_ }
. (Join-Path $root 'src\dchu.ps1')
. (Join-Path $root 'src\fancurve.ps1')
$psB13=((Get-WmiPackage 13).Bytes | ForEach-Object {'{0:X2}' -f $_}) -join ''
$psApp2=((Get-AppSettingPage 2).Bytes | ForEach-Object {'{0:X2}' -f $_}) -join ''
$rB13=($out | Where-Object {$_ -like 'B13 *'}) -replace '^B13 ',''
$rApp2=($out | Where-Object {$_ -like 'APP2 *'}) -replace '^APP2 ',''
$b13Ok=([string]$rB13 -eq $psB13); $app2Ok=([string]$rApp2 -eq $psApp2)
Write-Host ("B13 byte-equal  = {0}" -f $b13Ok)
Write-Host ("APP2 byte-equal = {0}" -f $app2Ok)
Write-Host ("EXE size        = {0:N0} bytes" -f (Get-Item $exe).Length)
if (-not ($b13Ok -and $app2Ok)) { throw 'Rust 与 PowerShell 只读字节不一致' }
Write-Host 'RUST PHASE1 VERIFY PASS'



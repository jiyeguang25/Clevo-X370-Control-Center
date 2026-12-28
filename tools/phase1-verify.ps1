# Phase 1 验收：编译 C# Core + CLI 只读/守卫自测 + 与 PowerShell 基线逐字节比对
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$cli=Join-Path $root 'src\ClevoHelper.Core.Cli\bin\Release\net10.0-windows\ClevoHelper.Core.Cli.dll'
dotnet build (Join-Path $root 'ClevoHelper.sln') -c Release | Out-Null
$out = dotnet $cli --self-test --readonly
$out | Where-Object { $_ -match '^(GUARD|PASS|FAIL|SELFTEST|NOTE|B13|APP2)' -and $_ -notmatch '^(B13|APP2) ' } | ForEach-Object { Write-Host $_ }
$fail = ($out | Where-Object { $_ -like 'FAIL*' -or $_ -like 'SELFTEST FAIL*' }).Count
if ($fail -gt 0) { throw 'Phase 1 CLI self-test failed' }

. (Join-Path $root 'src\dchu.ps1')
. (Join-Path $root 'src\fancurve.ps1')
$psB13=($PSVersionTable.PSVersion.Major -ge 7)
$b13=(Get-WmiPackage 13).Bytes
$app2=(Get-AppSettingPage 2).Bytes
$psB13Hex=($b13 | ForEach-Object { '{0:X2}' -f $_ }) -join ''
$psApp2Hex=($app2 | ForEach-Object { '{0:X2}' -f $_ }) -join ''
$csB13=($out | Where-Object { $_ -like 'B13 *' }) -replace '^B13 ',''
$csApp2=($out | Where-Object { $_ -like 'APP2 *' }) -replace '^APP2 ',''
$b13Ok=($csB13 -eq $psB13Hex)
$app2Ok=($csApp2 -eq $psApp2Hex)
Write-Host ("B13 byte-equal  = {0}" -f $b13Ok)
Write-Host ("APP2 byte-equal = {0}" -f $app2Ok)
if (-not ($b13Ok -and $app2Ok)) { throw 'C# 与 PowerShell 只读字节不一致，禁止进入 Phase 2' }
Write-Host 'PHASE1 VERIFY PASS'

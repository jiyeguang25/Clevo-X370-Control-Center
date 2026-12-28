# Phase 2 验收：编译 + 托盘小窗横/竖排 + 深浅主题 + 100/125/150% DPI 极值截图与几何断言
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
dotnet build (Join-Path $root 'ClevoHelper.sln') -c Release | Out-Null
$exe=Join-Path $root 'src\ClevoHelper.App\bin\Release\net10.0-windows\ClevoHelper.dll'
$out=Join-Path $root 'artifacts\csharp-phase2'
foreach($theme in 'dark','light'){
  $result = dotnet $exe --mock-stress --out $out --theme $theme
  $result | Where-Object { $_ -match '^(RENDER|FAIL|PHASE2)' } | ForEach-Object { Write-Host $_ }
  if ($LASTEXITCODE -ne 0) { throw "Phase 2 stress failed for $theme" }
}
Write-Host 'PHASE2 VERIFY PASS'

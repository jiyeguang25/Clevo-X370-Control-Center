# Phase 3 验收：编译 + MainWindow 3 页 + 3 分段 + 深浅主题字典 + 100/125/150% DPI 极值几何断言
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
dotnet build (Join-Path $root 'ClevoHelper.sln') -c Release | Out-Null
$exe=Join-Path $root 'src\ClevoHelper.App\bin\Release\net10.0-windows\ClevoHelper.dll'
$out=Join-Path $root 'artifacts\csharp-phase3'
foreach($theme in 'dark','light'){
  $result = dotnet $exe --mock-stress --out $out --theme $theme
  $result | Where-Object { $_ -match '^(FAIL|STRESS)' } | ForEach-Object { Write-Host "[$theme] $_" }
  if ($LASTEXITCODE -ne 0) { throw "Phase 3 stress failed for $theme" }
}
Write-Host 'PHASE3 VERIFY PASS'

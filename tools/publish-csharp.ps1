# Phase 4 发布：C# 单文件 EXE + SHA-256 + 旧版 v6.1 应急回滚备份
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$dist=Join-Path $root 'dist'
New-Item -ItemType Directory -Path $dist -Force | Out-Null
$old=Join-Path $dist 'ClevoHelper.exe'
$backup=Join-Path $dist 'ClevoHelper-v6.1-backup.exe'
if(Test-Path $old){ Copy-Item $old $backup -Force; Write-Host "BACKUP $backup" }
dotnet publish (Join-Path $root 'src\ClevoHelper.App\ClevoHelper.App.csproj') `
  -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -o $dist 2>&1 | Select-Object -Last 6
$exe=Join-Path $dist 'ClevoHelper.exe'
$hash=(Get-FileHash $exe -Algorithm SHA256).Hash
"$hash  ClevoHelper.exe" | Set-Content (Join-Path $dist 'ClevoHelper.exe.sha256') -Encoding ASCII
Get-ChildItem $dist -Filter '*.pdb' | Remove-Item -Force -ErrorAction SilentlyContinue
Write-Host ("EXE {0:N0} bytes" -f (Get-Item $exe).Length)
Write-Host ("SHA256 {0}" -f $hash)

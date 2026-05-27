# 部署 bing-wallpaper-changer 到 %LOCALAPPDATA%\Programs\BingWallpaperChanger
$ErrorActionPreference = 'Stop'

$root = Split-Path $PSScriptRoot -Parent
$install = Join-Path $env:LOCALAPPDATA 'Programs\BingWallpaperChanger'
$release = Join-Path $root 'target\release\bing-wallpaper-changer.exe'

if (-not (Test-Path $release)) {
    Push-Location $root
    cargo build --release
    Pop-Location
}

New-Item -ItemType Directory -Force -Path $install | Out-Null
Copy-Item $release (Join-Path $install 'bing-wallpaper-changer.exe') -Force
Copy-Item (Join-Path $root 'config.example.json') (Join-Path $install 'config.json') -Force
Copy-Item (Join-Path $root 'scripts\set-lockscreen-winrt.ps1') (Join-Path $install 'set-lockscreen-winrt.ps1') -Force

Write-Host "已部署到 $install"
Get-ChildItem $install | Format-Table Name, Length, LastWriteTime

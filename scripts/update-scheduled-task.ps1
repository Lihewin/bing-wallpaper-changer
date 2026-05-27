# 以管理员身份运行：更新 AutoBingWallpaper 计划任务指向 Rust 版 exe
#Requires -RunAsAdministrator
$ErrorActionPreference = 'Stop'

$install = Join-Path $env:LOCALAPPDATA 'Programs\BingWallpaperChanger'
$exe = Join-Path $install 'bing-wallpaper-changer.exe'
if (-not (Test-Path $exe)) {
    Write-Error "未找到 $exe ，请先运行 scripts\deploy.ps1"
}

$xml = Join-Path $PSScriptRoot '..\AutoBingWallpaper.task.xml'
if (-not (Test-Path $xml)) {
    Write-Error "未找到任务定义 $xml"
}

schtasks /Create /TN 'AutoBingWallpaper' /XML $xml /F
Write-Host '计划任务已更新:'
schtasks /Query /TN 'AutoBingWallpaper' /V /FO LIST | Select-String '要运行的任务|起始于|计划类型|重复'

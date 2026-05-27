# Win11 当前用户锁屏：LockScreen.SetImageFileAsync（需已登录会话）
param(
    [Parameter(Mandatory = $true)]
    [string]$ImagePath
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $ImagePath)) {
    Write-Error "Image not found: $ImagePath"
}

Add-Type -AssemblyName System.Runtime.WindowsRuntime
[Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime] | Out-Null
[Windows.System.UserProfile.LockScreen, Windows.System.UserProfile, ContentType = WindowsRuntime] | Out-Null

$asTaskMethods = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' }
$asOp = ($asTaskMethods | Where-Object { $_.IsGenericMethodDefinition -and $_.GetParameters().Count -eq 1 })[0]
$asAction = ($asTaskMethods | Where-Object { -not $_.IsGenericMethodDefinition -and $_.GetParameters().Count -eq 1 })[0]

$file = $asOp.MakeGenericMethod([Windows.Storage.StorageFile]).Invoke(
    $null,
    @([Windows.Storage.StorageFile]::GetFileFromPathAsync($ImagePath))
).GetAwaiter().GetResult()

$asAction.Invoke($null, @([Windows.System.UserProfile.LockScreen]::SetImageFileAsync($file))).GetAwaiter().GetResult()

Write-Output 'OK'

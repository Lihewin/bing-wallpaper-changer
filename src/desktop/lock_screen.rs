//! 锁屏壁纸多路应用：WinRT → HKCU → HKLM。

use crate::desktop::wallpaper::registry_friendly_path;
use crate::error::Result;
use crate::paths;
use crate::platform::registry::RegKey;
use crate::{error, info, warn};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const HKLM_PERSONALIZATION_CSP: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\PersonalizationCSP";
const HKCU_LOCK_SCREEN: &str = r"Software\Microsoft\Windows\CurrentVersion\Lock Screen";
const HKCU_CDM: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";

/// 把 `image_path` 设置为锁屏壁纸，依次尝试 WinRT、HKCU、HKLM，任一成功即返回 true。
pub fn apply_lock_screen(image_path: &Path) -> Result<bool> {
    if !image_path.exists() {
        error!("锁屏壁纸文件不存在 path={image_path:?}");
        return Ok(false);
    }
    if std::fs::metadata(image_path)?.len() == 0 {
        error!("锁屏壁纸文件为空 path={image_path:?}");
        return Ok(false);
    }

    let lock_dst = paths::lock_screen_image_path();
    std::fs::copy(image_path, &lock_dst)?;
    let lock_path = registry_friendly_path(&lock_dst);
    info!("设置锁屏壁纸（固定图片） path={lock_path}");

    disable_lock_screen_spotlight_and_slideshow()?;
    clear_hklm_lock_screen_csp();

    let mut ok = false;

    if invoke_winrt(&lock_path) {
        info!("锁屏壁纸设置成功 (WinRT LockScreen.SetImageFileAsync)");
        ok = true;
    } else {
        warn!("WinRT 锁屏设置失败，尝试注册表回退");
    }

    if write_user_level(&lock_path)? {
        ok = true;
    }

    if write_hklm_csp(&lock_path)? {
        ok = true;
    }

    Ok(ok)
}

fn clear_hklm_lock_screen_csp() {
    if let Ok(key) = RegKey::open(HKEY_LOCAL_MACHINE, HKLM_PERSONALIZATION_CSP) {
        for name in [
            "LockScreenImagePath",
            "LockScreenImageUrl",
            "LockScreenImageStatus",
        ] {
            let _ = key.delete_value(name);
        }
        info!("已清除 HKLM PersonalizationCSP 锁屏项（避免无效路径导致黑屏）");
    }
}

fn invoke_winrt(image_path: &str) -> bool {
    let script_path = paths::exe_dir().join("set-lockscreen-winrt.ps1");
    let output = if script_path.exists() {
        let mut command = Command::new("powershell");
        command.creation_flags(CREATE_NO_WINDOW);
        command
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                script_path.to_str().unwrap_or_default(),
                "-ImagePath",
                image_path,
            ])
            .output()
    } else {
        let escaped = image_path.replace('\'', "''");
        let inline = inline_script(&escaped);
        let mut command = Command::new("powershell");
        command.creation_flags(CREATE_NO_WINDOW);
        command
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &inline,
            ])
            .output()
    };

    match output {
        Ok(o) if o.status.success() => true,
        Ok(o) => {
            warn!(
                "WinRT 锁屏 PowerShell 失败 status={:?} stderr={}",
                o.status,
                String::from_utf8_lossy(&o.stderr)
            );
            false
        }
        Err(e) => {
            warn!("无法启动 PowerShell 设置锁屏: {e}");
            false
        }
    }
}

fn inline_script(escaped_path: &str) -> String {
    format!(
        r#"
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime] | Out-Null
[Windows.System.UserProfile.LockScreen, Windows.System.UserProfile, ContentType = WindowsRuntime] | Out-Null
$m = [System.WindowsRuntimeSystemExtensions].GetMethods() | ? {{ $_.Name -eq 'AsTask' }}
$asOp = ($m | ? {{ $_.IsGenericMethodDefinition }})[0]
$asAct = ($m | ? {{ -not $_.IsGenericMethodDefinition }})[0]
$f = $asOp.MakeGenericMethod([Windows.Storage.StorageFile]).Invoke($null, @([Windows.Storage.StorageFile]::GetFileFromPathAsync('{escaped_path}'))) | % {{ $_.GetAwaiter().GetResult() }}
$asAct.Invoke($null, @([Windows.System.UserProfile.LockScreen]::SetImageFileAsync($f))) | % {{ $_.GetAwaiter().GetResult() }}
"#
    )
}

fn write_hklm_csp(abs_path: &str) -> Result<bool> {
    match RegKey::create(HKEY_LOCAL_MACHINE, HKLM_PERSONALIZATION_CSP) {
        Ok(key) => {
            key.set_u32("LockScreenImageStatus", 1)?;
            key.set_string("LockScreenImagePath", abs_path)?;
            key.set_string("LockScreenImageUrl", abs_path)?;
            info!("锁屏壁纸设置成功 (HKLM PersonalizationCSP) path={abs_path}");
            Ok(true)
        }
        Err(e) => {
            warn!("HKLM 锁屏设置需要管理员权限: {e}");
            Ok(false)
        }
    }
}

fn write_user_level(abs_path: &str) -> Result<bool> {
    let lock = RegKey::create(HKEY_CURRENT_USER, HKCU_LOCK_SCREEN)?;
    lock.set_string("LockScreenImagePath", abs_path)?;
    lock.set_u32("LockScreenImageStatus", 1)?;
    info!("已写入用户级锁屏注册表 path={abs_path}");
    Ok(true)
}

fn disable_lock_screen_spotlight_and_slideshow() -> Result<()> {
    if let Ok(desktop) = RegKey::open(HKEY_CURRENT_USER, r"Control Panel\Desktop") {
        let _ = desktop.set_string("LockScreenAutoLockActive", "0");
    }

    if let Ok(cdm) = RegKey::open(HKEY_CURRENT_USER, HKCU_CDM) {
        let _ = cdm.set_u32("RotatingLockScreenEnabled", 0);
        let _ = cdm.set_u32("RotatingLockScreenOverlayEnabled", 0);
        let _ = cdm.set_u32("SubscribedContent-338387Enabled", 0);
    }

    if let Ok(lock) = RegKey::open(HKEY_CURRENT_USER, HKCU_LOCK_SCREEN) {
        let _ = lock.set_u32("SlideshowEnabled", 0);
    }

    info!("已关闭锁屏 Windows 聚焦/幻灯片，切换为图片模式");
    Ok(())
}

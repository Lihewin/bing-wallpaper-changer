//! 桌面壁纸：注册表样式 + `SystemParametersInfoW`。

use crate::error::Result;
use crate::platform::registry::RegKey;
use crate::{error, info};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDWININICHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
};

const WALLPAPER_STYLES: &[(&str, &str, &str)] = &[
    ("fill", "10", "0"),
    ("fit", "6", "0"),
    ("stretch", "2", "0"),
    ("tile", "0", "1"),
    ("center", "0", "0"),
    ("span", "22", "0"),
];

pub fn set_wallpaper_style(style: &str) -> Result<bool> {
    let values = WALLPAPER_STYLES
        .iter()
        .find(|(s, _, _)| s.eq_ignore_ascii_case(style))
        .map(|(_, ws, tw)| (*ws, *tw));

    let Some((wallpaper_style, tile_wallpaper)) = values else {
        error!("未知的壁纸样式 style={style}");
        return Ok(false);
    };

    let desktop = RegKey::open(HKEY_CURRENT_USER, r"Control Panel\Desktop")?;
    desktop.set_string("WallpaperStyle", wallpaper_style)?;
    desktop.set_string("TileWallpaper", tile_wallpaper)?;

    info!("注册表壁纸样式已设置 style={style} wallpaper_style={wallpaper_style} tile_wallpaper={tile_wallpaper}");
    Ok(true)
}

/// 通过 `SPI_SETDESKWALLPAPER` 应用桌面壁纸。
pub fn apply_desktop(abs_path: &str) -> Result<bool> {
    let wide: Vec<u16> = OsStr::new(abs_path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let flags = SPIF_UPDATEINIFILE | SPIF_SENDWININICHANGE;

    unsafe {
        let ok = SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut _),
            flags,
        )
        .is_ok();

        if ok {
            if let Ok(desktop) = RegKey::open(HKEY_CURRENT_USER, r"Control Panel\Desktop") {
                desktop.set_string("Wallpaper", abs_path)?;
            }
            info!("桌面壁纸设置成功");
            Ok(true)
        } else {
            error!("SystemParametersInfoW 返回失败");
            Ok(false)
        }
    }
}

/// 把路径转成注册表友好的字符串（去 `\\?\` 前缀、统一反斜杠）。
pub fn registry_friendly_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    let trimmed = s.strip_prefix(r"\\?\").unwrap_or(&s);
    trimmed.replace('/', "\\")
}

//! `DesktopWallpaper` 默认实现：组合桌面 SPI 与锁屏多路。

use crate::desktop::lock_screen::apply_lock_screen;
use crate::desktop::wallpaper::{apply_desktop, registry_friendly_path, set_wallpaper_style};
use crate::error::Result;
use crate::ports::DesktopWallpaper;
use crate::{error, info, warn};
use std::path::Path;

#[derive(Default)]
pub struct DesktopService;

impl DesktopWallpaper for DesktopService {
    fn set_style(&self, style: &str) -> Result<bool> {
        set_wallpaper_style(style)
    }

    fn apply(&self, image_path: &Path, set_lock_screen: bool) -> Result<bool> {
        let abs_path = image_path
            .canonicalize()
            .unwrap_or_else(|_| image_path.to_path_buf());
        let abs_str = registry_friendly_path(&abs_path);
        info!("设置桌面壁纸 path={abs_str}");

        if !image_path.exists() {
            error!("壁纸文件不存在 path={abs_str}");
            return Ok(false);
        }
        if std::fs::metadata(image_path)?.len() == 0 {
            error!("壁纸文件为空 path={abs_str}");
            return Ok(false);
        }

        let desktop_ok = apply_desktop(&abs_str)?;
        if desktop_ok && set_lock_screen {
            match apply_lock_screen(image_path) {
                Ok(true) => info!("桌面和锁屏壁纸均已设置"),
                Ok(false) => warn!("桌面壁纸已设置，但锁屏壁纸设置失败"),
                Err(e) => warn!("锁屏壁纸设置异常: {e}"),
            }
        }
        Ok(desktop_ok)
    }
}

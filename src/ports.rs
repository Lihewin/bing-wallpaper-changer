//! 业务边界 trait —— 编排器只依赖这些 trait，具体实现可替换。

use crate::error::Result;
use crate::models::{DaylightWindow, WallpaperInfo, WallpaperMode};
use chrono::{DateTime, FixedOffset};
use std::path::{Path, PathBuf};

/// 拉取壁纸元数据（市场 API / 日缓存），不含编排层重试。
pub trait WallpaperCatalog {
    fn fetch_wallpapers(&self) -> Result<Option<Vec<WallpaperInfo>>>;
}

/// 按 URL 下载原始字节（WinHTTP 等传输层）。
pub trait ImageFetcher: Send + Sync {
    fn get_bytes(&self, url: &str) -> Result<Vec<u8>>;
}

/// current/next 磁盘状态与竞争下载落盘。
pub trait WallpaperStore {
    fn has_next_wallpaper(&self) -> bool;
    fn promote_next_to_current(&self) -> Result<bool>;
    fn current_wallpaper_path(&self) -> PathBuf;
    fn download_current_and_next(
        &self,
        list: &[WallpaperInfo],
        mode: WallpaperMode,
    ) -> Result<(bool, bool)>;
    fn download_next_only(&self, list: &[WallpaperInfo], mode: WallpaperMode) -> Result<bool>;
}

/// 桌面样式、SPI 设壁纸与可选锁屏。
pub trait DesktopWallpaper {
    fn set_style(&self, style: &str) -> Result<bool>;
    fn apply(&self, image_path: &Path, set_lock_screen: bool) -> Result<bool>;
}

/// 按地理位置评估昼夜，供选图模式使用。
pub trait DaylightProvider {
    fn evaluate(&self, moment: Option<DateTime<FixedOffset>>) -> DaylightWindow;
}

//! 配置与图片缓存目录解析。

use std::path::PathBuf;

const APP_DIR_NAME: &str = "BingWallpaperChanger";
const CACHE_SUBDIR: &str = "cache";
const IMAGES_SUBDIR: &str = "images";
const LOCK_SCREEN_FILENAME: &str = "lockscreen.jpg";
const LOG_FILENAME: &str = "bing_wallpaper_changer.log";

pub const CURRENT_WALLPAPER_FILENAME: &str = "bing_wallpaper_temp.jpg";
pub const NEXT_WALLPAPER_FILENAME: &str = "bing_wallpaper_next.jpg";

fn env_path(var: &str) -> PathBuf {
    std::env::var(var)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

pub fn local_app_data_root() -> PathBuf {
    env_path("LOCALAPPDATA").join(APP_DIR_NAME)
}

pub fn images_dir() -> PathBuf {
    local_app_data_root().join(IMAGES_SUBDIR)
}

pub fn cache_dir() -> PathBuf {
    local_app_data_root().join(CACHE_SUBDIR)
}

pub fn current_wallpaper_path() -> PathBuf {
    images_dir().join(CURRENT_WALLPAPER_FILENAME)
}

pub fn next_wallpaper_path() -> PathBuf {
    images_dir().join(NEXT_WALLPAPER_FILENAME)
}

/// 锁屏专用副本（普通路径，供 WinRT / 注册表使用）。
pub fn lock_screen_image_path() -> PathBuf {
    local_app_data_root().join(LOCK_SCREEN_FILENAME)
}

pub fn log_file_path() -> PathBuf {
    env_path("APPDATA").join(LOG_FILENAME)
}

/// 按 ISO 日期生成日缓存文件名。
pub fn cache_filename(iso_date: &str) -> String {
    format!("wallpapers_{iso_date}.json")
}

pub fn cache_path_for_date(iso_date: &str) -> PathBuf {
    cache_dir().join(cache_filename(iso_date))
}

/// 判断 cache 目录下的文件名是否为壁纸缓存文件。
pub fn is_cache_file(name: &str) -> bool {
    name.starts_with("wallpapers_") && name.ends_with(".json")
}

/// 可执行文件所在目录（配置与二进制同目录）。
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_file_path() -> PathBuf {
    exe_dir().join("config.json")
}

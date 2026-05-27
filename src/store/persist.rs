//! current/next 壁纸文件的原子写入与升级。

use crate::error::Result;
use crate::info;
use crate::paths::{self, CURRENT_WALLPAPER_FILENAME, NEXT_WALLPAPER_FILENAME};
use crate::warn;
use std::path::{Path, PathBuf};

pub struct WallpaperPaths {
    storage_dir: PathBuf,
}

impl WallpaperPaths {
    pub fn new() -> Result<Self> {
        let storage_dir = paths::images_dir();
        std::fs::create_dir_all(&storage_dir)?;
        Ok(Self { storage_dir })
    }

    pub fn current(&self) -> PathBuf {
        self.storage_dir.join(CURRENT_WALLPAPER_FILENAME)
    }

    pub fn next(&self) -> PathBuf {
        self.storage_dir.join(NEXT_WALLPAPER_FILENAME)
    }

    pub fn has_next(&self) -> bool {
        let path = self.next();
        match std::fs::metadata(&path) {
            Ok(meta) if meta.len() > 0 => {
                info!("发现 next 壁纸文件 path={path:?}");
                true
            }
            _ => {
                info!("未发现 next 壁纸文件");
                false
            }
        }
    }

    /// 将 next 文件升级为 current；若不存在 next 则返回 false。
    pub fn promote_next_to_current(&self) -> Result<bool> {
        if !self.has_next() {
            warn!("无法升级: next 壁纸文件不存在");
            return Ok(false);
        }

        let current = self.current();
        let next = self.next();

        if current.exists() {
            if let Err(e) = std::fs::remove_file(&current) {
                warn!("删除旧 current 壁纸失败: {e}");
            } else {
                info!("已删除旧的 current 壁纸 path={current:?}");
            }
        }

        std::fs::rename(&next, &current)?;
        info!("成功将 next 壁纸升级为 current 壁纸");
        Ok(true)
    }
}

/// `*.jpg.tmp` 原子写入。
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("jpg.tmp");
    std::fs::write(&temp, bytes)?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

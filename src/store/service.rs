//! `WallpaperStore` 默认实现：组合候选下载与持久化模块。

use crate::config::ImageConfig;
use crate::error::Result;
use crate::info;
use crate::models::{WallpaperInfo, WallpaperMode};
use crate::platform::random;
use crate::ports::{ImageFetcher, WallpaperStore};
use crate::store::candidate::{download_and_rank, ScoredCandidate};
use crate::store::persist::{write_bytes_atomic, WallpaperPaths};
use std::path::PathBuf;
use std::sync::Arc;

pub struct ImageStore<F: ImageFetcher + Send + Sync + 'static> {
    fetcher: Arc<F>,
    paths: WallpaperPaths,
    min_width: u32,
    min_height: u32,
}

impl<F: ImageFetcher + Send + Sync + 'static> ImageStore<F> {
    pub fn new(image: &ImageConfig, fetcher: Arc<F>) -> Result<Self> {
        Ok(Self {
            fetcher,
            paths: WallpaperPaths::new()?,
            min_width: image.min_width,
            min_height: image.min_height,
        })
    }

    fn rank(
        &self,
        list: &[WallpaperInfo],
        mode: WallpaperMode,
        desired: usize,
    ) -> Result<Vec<ScoredCandidate>> {
        download_and_rank(
            Arc::clone(&self.fetcher),
            list,
            mode,
            desired,
            self.min_width,
            self.min_height,
        )
    }
}

impl<F: ImageFetcher + Send + Sync + 'static> WallpaperStore for ImageStore<F> {
    fn has_next_wallpaper(&self) -> bool {
        self.paths.has_next()
    }

    fn promote_next_to_current(&self) -> Result<bool> {
        self.paths.promote_next_to_current()
    }

    fn current_wallpaper_path(&self) -> PathBuf {
        self.paths.current()
    }

    fn download_current_and_next(
        &self,
        list: &[WallpaperInfo],
        mode: WallpaperMode,
    ) -> Result<(bool, bool)> {
        info!("开始下载 current 和 next 壁纸 mode={}", mode.as_str());

        let candidates = self.rank(list, mode, 2)?;
        if candidates.is_empty() {
            return Ok((false, false));
        }

        let (current_candidate, next_candidate) = if candidates.len() == 1 {
            (Some(&candidates[0]), None)
        } else {
            let idx = random::gen_range(2.min(candidates.len()))?;
            let current = &candidates[idx];
            let next = if candidates.len() > 1 {
                Some(&candidates[1 - idx])
            } else {
                None
            };
            (Some(current), next)
        };

        let mut current_ok = false;
        let mut next_ok = false;

        if let Some(c) = current_candidate {
            write_bytes_atomic(&self.paths.current(), &c.bytes)?;
            info!("设置 current 壁纸 path={:?}", self.paths.current());
            current_ok = true;
        }

        if let Some(n) = next_candidate {
            write_bytes_atomic(&self.paths.next(), &n.bytes)?;
            info!("设置 next 壁纸 path={:?}", self.paths.next());
            next_ok = true;
        }

        Ok((current_ok, next_ok))
    }

    fn download_next_only(&self, list: &[WallpaperInfo], mode: WallpaperMode) -> Result<bool> {
        info!("开始下载新的 next 壁纸 mode={}", mode.as_str());

        let candidates = self.rank(list, mode, 2)?;
        if candidates.is_empty() {
            return Ok(false);
        }

        let idx = random::gen_range(candidates.len())?;
        let chosen = &candidates[idx];

        write_bytes_atomic(&self.paths.next(), &chosen.bytes)?;
        info!("设置 next 壁纸 path={:?}", self.paths.next());
        Ok(true)
    }
}

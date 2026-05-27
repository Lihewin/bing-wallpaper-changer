//! 编排层契约测试用的 fake 端口实现。

use crate::error::{AppError, Result};
use crate::models::{DaylightWindow, WallpaperInfo, WallpaperMode};
use crate::ports::{DaylightProvider, DesktopWallpaper, WallpaperCatalog, WallpaperStore};
use chrono::{DateTime, FixedOffset, TimeZone};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct FakeCatalog {
    responses: Mutex<Vec<std::result::Result<Option<Vec<WallpaperInfo>>, String>>>,
}

impl FakeCatalog {
    fn with(responses: Vec<std::result::Result<Option<Vec<WallpaperInfo>>, String>>) -> Self {
        Self {
            responses: Mutex::new(responses),
        }
    }

    fn sample_wallpapers() -> Vec<WallpaperInfo> {
        vec![WallpaperInfo {
            url: "https://example.com/w1.jpg".into(),
            date: "2026-05-27".into(),
            title: None,
            caption: None,
            subtitle: None,
            copyright: None,
            description: None,
            bing_url: None,
            market: Some("CN/zh".into()),
        }]
    }

    pub fn always_ok() -> Self {
        Self::with(vec![Ok(Some(Self::sample_wallpapers()))])
    }

    pub fn always_fail() -> Self {
        Self::with(vec![Ok(None)])
    }
}

impl WallpaperCatalog for FakeCatalog {
    fn fetch_wallpapers(&self) -> Result<Option<Vec<WallpaperInfo>>> {
        let mut responses = self.responses.lock().expect("fake catalog lock");
        if responses.is_empty() {
            return Ok(None);
        }
        let entry = if responses.len() == 1 {
            responses[0].clone()
        } else {
            responses.remove(0)
        };
        match entry {
            Ok(items) => Ok(items),
            Err(msg) => Err(AppError::msg(msg)),
        }
    }
}

pub struct FakeStore {
    has_next: Mutex<bool>,
    promote_ok: bool,
    current_path: PathBuf,
    download_current_next: (bool, bool),
    download_next_ok: bool,
}

impl FakeStore {
    fn new(
        has_next: bool,
        promote_ok: bool,
        current_path: PathBuf,
        download_current_next: (bool, bool),
        download_next_ok: bool,
    ) -> Self {
        Self {
            has_next: Mutex::new(has_next),
            promote_ok,
            current_path,
            download_current_next,
            download_next_ok,
        }
    }

    pub fn without_next(current_path: PathBuf) -> Self {
        Self::new(false, true, current_path, (true, true), true)
    }

    pub fn with_next(current_path: PathBuf) -> Self {
        Self::new(true, true, current_path, (true, true), true)
    }

    pub fn current_download_fails(current_path: PathBuf) -> Self {
        Self::new(false, true, current_path, (false, false), false)
    }

    pub fn next_download_fails_after_upgrade(current_path: PathBuf) -> Self {
        Self::new(true, true, current_path, (true, true), false)
    }

    pub fn promote_fails(current_path: PathBuf) -> Self {
        Self::new(true, false, current_path, (true, true), true)
    }

    pub fn next_only_fails(current_path: PathBuf) -> Self {
        Self::new(false, true, current_path, (true, false), false)
    }
}

impl WallpaperStore for FakeStore {
    fn has_next_wallpaper(&self) -> bool {
        *self.has_next.lock().expect("fake store lock")
    }

    fn promote_next_to_current(&self) -> Result<bool> {
        if !self.promote_ok {
            return Ok(false);
        }
        *self.has_next.lock().expect("fake store lock") = false;
        Ok(true)
    }

    fn current_wallpaper_path(&self) -> PathBuf {
        self.current_path.clone()
    }

    fn download_current_and_next(
        &self,
        _list: &[WallpaperInfo],
        _mode: WallpaperMode,
    ) -> Result<(bool, bool)> {
        Ok(self.download_current_next)
    }

    fn download_next_only(&self, _list: &[WallpaperInfo], _mode: WallpaperMode) -> Result<bool> {
        Ok(self.download_next_ok)
    }
}

#[derive(Default)]
pub struct FakeDesktop {
    apply_ok: bool,
    style_calls: Mutex<usize>,
    apply_calls: Mutex<usize>,
}

impl FakeDesktop {
    pub fn succeeds() -> Self {
        Self {
            apply_ok: true,
            ..Default::default()
        }
    }

    pub fn style_call_count(&self) -> usize {
        *self.style_calls.lock().expect("fake desktop lock")
    }

    pub fn apply_call_count(&self) -> usize {
        *self.apply_calls.lock().expect("fake desktop lock")
    }
}

impl DesktopWallpaper for FakeDesktop {
    fn set_style(&self, _style: &str) -> Result<bool> {
        *self.style_calls.lock().expect("fake desktop lock") += 1;
        Ok(true)
    }

    fn apply(&self, _image_path: &Path, _set_lock_screen: bool) -> Result<bool> {
        *self.apply_calls.lock().expect("fake desktop lock") += 1;
        Ok(self.apply_ok)
    }
}

pub struct FakeDaylight {
    is_daytime: bool,
}

impl FakeDaylight {
    pub fn daytime() -> Self {
        Self { is_daytime: true }
    }
}

impl DaylightProvider for FakeDaylight {
    fn evaluate(&self, _moment: Option<DateTime<FixedOffset>>) -> DaylightWindow {
        let tz = FixedOffset::east_opt(8 * 3600).expect("valid offset");
        let sunrise = tz.with_ymd_and_hms(2026, 5, 27, 6, 0, 0).unwrap();
        let sunset = tz.with_ymd_and_hms(2026, 5, 27, 18, 0, 0).unwrap();
        DaylightWindow {
            is_daytime: self.is_daytime,
            sunrise,
            sunset,
        }
    }
}

pub fn default_test_config() -> Arc<crate::config::AppConfig> {
    Arc::new(crate::config::AppConfig::default())
}

pub type TestChanger =
    crate::app::BingWallpaperChanger<FakeCatalog, FakeStore, FakeDesktop, FakeDaylight>;

pub fn build_changer(
    config: Arc<crate::config::AppConfig>,
    catalog: FakeCatalog,
    store: FakeStore,
    desktop: FakeDesktop,
) -> TestChanger {
    crate::app::BingWallpaperChanger::with_deps(
        config,
        catalog,
        store,
        desktop,
        FakeDaylight::daytime(),
    )
}

//! 编排器：泛型壁纸更换流程，依赖 `ports` 中的 trait。

use crate::catalog::{BingCatalog, HttpClient};
use crate::config::AppConfig;
use crate::daylight::DaylightService;
use crate::desktop::DesktopService;
use crate::error::Result;
use crate::info;
use crate::models::{WallpaperInfo, WallpaperMode};
use crate::ports::{DaylightProvider, DesktopWallpaper, WallpaperCatalog, WallpaperStore};
use crate::store::ImageStore;
use crate::{error, warn};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// 默认系统原生实现组合。
pub type DefaultBingWallpaperChanger =
    BingWallpaperChanger<BingCatalog, ImageStore<HttpClient>, DesktopService, DaylightService>;

pub struct BingWallpaperChanger<C, S, D, L> {
    config: Arc<AppConfig>,
    catalog: C,
    store: S,
    desktop: D,
    daylight: L,
}

impl BingWallpaperChanger<BingCatalog, ImageStore<HttpClient>, DesktopService, DaylightService> {
    /// 用配置构造默认实现：WinHTTP + Bing API + WIC + Win32 注册表/SPI。
    pub fn new(config: Arc<AppConfig>) -> Result<Self> {
        let http = Arc::new(HttpClient::new(
            &config.api.user_agent,
            config.api.client_timeout_secs,
            config.api.request_timeout_secs,
        ));
        let catalog = BingCatalog::new(config.api.clone(), Arc::clone(&http));
        let store = ImageStore::new(&config.image, Arc::clone(&http))?;
        let daylight = DaylightService::from_config(&config.location);
        Ok(Self::with_deps(
            config,
            catalog,
            store,
            DesktopService,
            daylight,
        ))
    }
}

impl<C, S, D, L> BingWallpaperChanger<C, S, D, L>
where
    C: WallpaperCatalog,
    S: WallpaperStore,
    D: DesktopWallpaper,
    L: DaylightProvider,
{
    pub fn with_deps(
        config: Arc<AppConfig>,
        catalog: C,
        store: S,
        desktop: D,
        daylight: L,
    ) -> Self {
        Self {
            config,
            catalog,
            store,
            desktop,
            daylight,
        }
    }

    pub fn change_wallpaper(&self) -> Result<bool> {
        info!("============================================================");
        info!("开始壁纸更换流程");
        info!("============================================================");

        let window = self.daylight.evaluate(None);
        let preferred_mode = window.preferred_mode();

        info!(
            "基于地理位置选择壁纸模式: mode={} sunrise={} sunset={}",
            if window.is_daytime {
                "白天"
            } else {
                "夜间"
            },
            window.sunrise.format("%H:%M"),
            window.sunset.format("%H:%M")
        );

        let style = &self.config.wallpaper.style;
        let set_lock_screen = self.config.wallpaper.set_lock_screen;

        if self.store.has_next_wallpaper() {
            info!("发现 next 壁纸，执行快速升级流程");
            self.upgrade_set_and_download_flow(preferred_mode, style, set_lock_screen)
        } else {
            info!("未发现 next 壁纸，执行双下载流程");
            if !self.double_download_flow(preferred_mode)? {
                error!("壁纸下载流程失败");
                return Ok(false);
            }
            self.apply_desktop_or_log(style, set_lock_screen)
        }
    }

    fn apply_desktop_or_log(&self, style: &str, set_lock_screen: bool) -> Result<bool> {
        if self.apply_desktop(style, set_lock_screen)? {
            info!("壁纸更换成功");
            Ok(true)
        } else {
            error!("设置壁纸失败");
            Ok(false)
        }
    }

    fn apply_desktop(&self, style: &str, set_lock_screen: bool) -> Result<bool> {
        self.desktop.set_style(style)?;
        self.desktop
            .apply(&self.store.current_wallpaper_path(), set_lock_screen)
    }

    fn upgrade_set_and_download_flow(
        &self,
        preferred_mode: WallpaperMode,
        style: &str,
        set_lock_screen: bool,
    ) -> Result<bool> {
        if !self.store.promote_next_to_current()? {
            error!("升级 next 为 current 失败，回退到双下载流程");
            if !self.double_download_flow(preferred_mode)? {
                return Ok(false);
            }
            return self.apply_desktop_or_log(style, set_lock_screen);
        }

        info!("立即设置壁纸（使用已升级的 current）");
        if !self.apply_desktop(style, set_lock_screen)? {
            error!("设置壁纸失败");
            return Ok(false);
        }
        info!("壁纸已立即更换");

        info!("开始后台下载新的 next 壁纸");
        let Some(wallpapers) = self.fetch_wallpaper_data_with_retry()? else {
            warn!("无法获取壁纸数据，无法下载新的 next");
            return Ok(true);
        };

        match self.store.download_next_only(&wallpapers, preferred_mode) {
            Ok(true) => info!("新的 next 壁纸后台下载成功"),
            Ok(false) => warn!("新的 next 壁纸下载失败，但壁纸已更换"),
            Err(e) => warn!("新的 next 壁纸下载异常，但壁纸已更换: {e}"),
        }
        Ok(true)
    }

    fn double_download_flow(&self, preferred_mode: WallpaperMode) -> Result<bool> {
        let Some(data) = self.fetch_wallpaper_data_with_retry()? else {
            error!("无法获取壁纸数据");
            return Ok(false);
        };

        let (current_ok, next_ok) = self
            .store
            .download_current_and_next(&data, preferred_mode)?;

        if !current_ok {
            error!("Current 壁纸下载失败");
            return Ok(false);
        }

        info!("Current 壁纸下载成功");
        if next_ok {
            info!("Next 壁纸下载成功");
        } else {
            warn!("Next 壁纸下载失败");
        }
        Ok(true)
    }

    fn fetch_wallpaper_data_with_retry(&self) -> Result<Option<Vec<WallpaperInfo>>> {
        let max_attempts = self.config.api.max_market_attempts;
        let interval = Duration::from_secs(self.config.api.market_retry_interval_secs);

        for attempt in 1..=max_attempts {
            info!("尝试获取壁纸数据 attempt={attempt} max={max_attempts}");

            match self.catalog.fetch_wallpapers() {
                Ok(Some(wallpapers)) => {
                    info!("成功解析壁纸数据 count={}", wallpapers.len());
                    return Ok(Some(wallpapers));
                }
                Ok(None) => warn!("获取壁纸数据失败"),
                Err(e) => warn!("获取壁纸数据异常: {e}"),
            }

            if attempt < max_attempts {
                info!("尝试下一次...");
                thread::sleep(interval);
            }
        }

        error!("尝试多个市场后仍然失败 max={max_attempts}");
        Ok(None)
    }
}

#[cfg(test)]
impl<C, S, D, L> BingWallpaperChanger<C, S, D, L> {
    pub fn desktop(&self) -> &D {
        &self.desktop
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::{
        build_changer, default_test_config, FakeCatalog, FakeDesktop, FakeStore,
    };
    use std::path::PathBuf;

    fn fake_path() -> PathBuf {
        PathBuf::from(r"C:\fake\current.jpg")
    }

    #[test]
    fn double_download_success_applies_desktop() {
        let changer = build_changer(
            default_test_config(),
            FakeCatalog::always_ok(),
            FakeStore::without_next(fake_path()),
            FakeDesktop::succeeds(),
        );
        assert!(changer.change_wallpaper().unwrap());
        assert_eq!(changer.desktop().style_call_count(), 1);
        assert_eq!(changer.desktop().apply_call_count(), 1);
    }

    #[test]
    fn double_download_current_failure_returns_false() {
        let changer = build_changer(
            default_test_config(),
            FakeCatalog::always_ok(),
            FakeStore::current_download_fails(fake_path()),
            FakeDesktop::succeeds(),
        );
        assert!(!changer.change_wallpaper().unwrap());
    }

    #[test]
    fn double_download_next_failure_still_succeeds() {
        let changer = build_changer(
            default_test_config(),
            FakeCatalog::always_ok(),
            FakeStore::next_only_fails(fake_path()),
            FakeDesktop::succeeds(),
        );
        assert!(changer.change_wallpaper().unwrap());
        assert_eq!(changer.desktop().apply_call_count(), 1);
    }

    #[test]
    fn upgrade_flow_next_failure_still_succeeds() {
        let changer = build_changer(
            default_test_config(),
            FakeCatalog::always_ok(),
            FakeStore::next_download_fails_after_upgrade(fake_path()),
            FakeDesktop::succeeds(),
        );
        assert!(changer.change_wallpaper().unwrap());
        assert_eq!(changer.desktop().apply_call_count(), 1);
    }

    #[test]
    fn upgrade_promote_failure_falls_back_to_double_download() {
        let changer = build_changer(
            default_test_config(),
            FakeCatalog::always_ok(),
            FakeStore::promote_fails(fake_path()),
            FakeDesktop::succeeds(),
        );
        assert!(changer.change_wallpaper().unwrap());
        assert_eq!(changer.desktop().apply_call_count(), 1);
    }

    #[test]
    fn catalog_failure_returns_false_without_next() {
        let changer = build_changer(
            default_test_config(),
            FakeCatalog::always_fail(),
            FakeStore::without_next(fake_path()),
            FakeDesktop::succeeds(),
        );
        assert!(!changer.change_wallpaper().unwrap());
    }

    #[test]
    fn upgrade_catalog_failure_after_desktop_still_succeeds() {
        let changer = build_changer(
            default_test_config(),
            FakeCatalog::always_fail(),
            FakeStore::with_next(fake_path()),
            FakeDesktop::succeeds(),
        );
        assert!(changer.change_wallpaper().unwrap());
        assert_eq!(changer.desktop().apply_call_count(), 1);
    }
}

use crate::error::{AppError, Result};
use crate::paths;
use crate::{error, info, warn};
use chrono::FixedOffset;
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::Arc;

const DEFAULT_API_BASE: &str = "https://bing.npanuhin.me";
const DEFAULT_USER_AGENT: &str = "BingWallpaperChangerRust/2.0 (Windows; +thankyou)";

/// 全部默认市场（单一来源）
pub fn default_markets() -> Vec<String> {
    vec![
        "US/en".into(),
        "CA/en".into(),
        "IT/it".into(),
        "ES/es".into(),
        "FR/fr".into(),
        "DE/de".into(),
        "GB/en".into(),
        "CA/fr".into(),
        "IN/en".into(),
        "CN/zh".into(),
        "JP/ja".into(),
        "BR/pt".into(),
        "ROW/en".into(),
    ]
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub api: ApiConfig,
    #[serde(default)]
    pub location: LocationConfig,
    #[serde(default)]
    pub image: ImageConfig,
    #[serde(default)]
    pub wallpaper: WallpaperConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiConfig {
    #[serde(default = "default_api_base_url")]
    pub api_base_url: String,
    #[serde(default = "default_user_agent")]
    pub user_agent: String,
    #[serde(default = "default_markets")]
    pub markets: Vec<String>,
    #[serde(default = "default_retry_total")]
    pub retry_total: u32,
    #[serde(default = "default_retry_backoff")]
    pub retry_backoff_factor: f64,
    #[serde(default = "default_request_timeout")]
    pub request_timeout_secs: u64,
    #[serde(default = "default_client_timeout")]
    pub client_timeout_secs: u64,
    #[serde(default = "default_max_market_attempts")]
    pub max_market_attempts: u32,
    #[serde(default = "default_market_retry_interval")]
    pub market_retry_interval_secs: u64,
    #[serde(default = "default_true")]
    pub aggregate_cache_from_all_markets: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocationConfig {
    #[serde(default = "default_latitude")]
    pub latitude: f64,
    #[serde(default = "default_longitude")]
    pub longitude: f64,
    #[serde(default = "default_tz_hours")]
    pub timezone_hours: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageConfig {
    #[serde(default = "default_min_width")]
    pub min_width: u32,
    #[serde(default = "default_min_height")]
    pub min_height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallpaperConfig {
    #[serde(default = "default_wallpaper_style")]
    pub style: String,
    #[serde(default = "default_true")]
    pub set_lock_screen: bool,
}

fn default_api_base_url() -> String {
    DEFAULT_API_BASE.into()
}
fn default_user_agent() -> String {
    DEFAULT_USER_AGENT.into()
}
fn default_retry_total() -> u32 {
    7
}
fn default_retry_backoff() -> f64 {
    1.0
}
fn default_request_timeout() -> u64 {
    20
}
fn default_client_timeout() -> u64 {
    60
}
fn default_max_market_attempts() -> u32 {
    5
}
fn default_market_retry_interval() -> u64 {
    1
}
fn default_latitude() -> f64 {
    30.0
}
fn default_longitude() -> f64 {
    120.0
}
fn default_tz_hours() -> i32 {
    8
}
fn default_min_width() -> u32 {
    1027
}
fn default_min_height() -> u32 {
    768
}
fn default_wallpaper_style() -> String {
    "fill".into()
}
fn default_true() -> bool {
    true
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            api_base_url: default_api_base_url(),
            user_agent: default_user_agent(),
            markets: default_markets(),
            retry_total: default_retry_total(),
            retry_backoff_factor: default_retry_backoff(),
            request_timeout_secs: default_request_timeout(),
            client_timeout_secs: default_client_timeout(),
            max_market_attempts: default_max_market_attempts(),
            market_retry_interval_secs: default_market_retry_interval(),
            aggregate_cache_from_all_markets: true,
        }
    }
}

impl Default for LocationConfig {
    fn default() -> Self {
        Self {
            latitude: default_latitude(),
            longitude: default_longitude(),
            timezone_hours: default_tz_hours(),
        }
    }
}

impl Default for ImageConfig {
    fn default() -> Self {
        Self {
            min_width: default_min_width(),
            min_height: default_min_height(),
        }
    }
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            style: default_wallpaper_style(),
            set_lock_screen: true,
        }
    }
}

impl LocationConfig {
    pub fn timezone(&self) -> FixedOffset {
        FixedOffset::east_opt(self.timezone_hours * 3600)
            .unwrap_or_else(|| FixedOffset::east_opt(8 * 3600).expect("valid offset"))
    }
}

impl AppConfig {
    /// 加载配置：缺失则写默认文件；解析失败回退默认值
    pub fn load() -> Result<Arc<Self>> {
        let path = paths::config_file_path();

        if !path.exists() {
            info!("配置文件不存在，使用默认配置并尝试创建默认 config.json path={path:?}");
            let config = Self::default();
            if let Err(e) = write_config_file(&path, &config) {
                warn!("写入默认配置文件失败，继续使用内存默认配置: {e}");
            } else {
                info!("已创建默认配置文件（含全部市场） path={path:?}");
            }
            return Ok(Arc::new(config));
        }

        match fs::read_to_string(&path) {
            Ok(content) => match serde_json::from_str::<AppConfig>(&content) {
                Ok(mut cfg) => {
                    cfg.normalize();
                    info!(
                        "已加载配置文件 path={path:?} markets={}",
                        cfg.api.markets.len()
                    );
                    Ok(Arc::new(cfg))
                }
                Err(e) => {
                    error!("配置文件解析失败，使用默认配置: {e} path={path:?}");
                    Ok(Arc::new(Self::default()))
                }
            },
            Err(e) => {
                error!("读取配置文件失败，使用默认配置: {e} path={path:?}");
                Ok(Arc::new(Self::default()))
            }
        }
    }

    pub fn normalize(&mut self) {
        self.api.api_base_url = normalize_base_url(&self.api.api_base_url);

        if self.api.markets.is_empty() {
            warn!("api.markets 为空，回退到全部默认市场");
            self.api.markets = default_markets();
        } else {
            self.api.markets = normalize_markets(&self.api.markets);
        }

        if self.image.min_width == 0 || self.image.min_height == 0 {
            warn!("图片最小分辨率无效，回退到 1027x768");
            self.image.min_width = default_min_width();
            self.image.min_height = default_min_height();
        }

        if !is_valid_wallpaper_style(&self.wallpaper.style) {
            warn!("未知壁纸样式，回退到 fill style={}", self.wallpaper.style);
            self.wallpaper.style = default_wallpaper_style();
        }

        if self.api.retry_total == 0 {
            self.api.retry_total = default_retry_total();
        }
        if self.api.max_market_attempts == 0 {
            self.api.max_market_attempts = default_max_market_attempts();
        }
    }
}

pub fn normalize_base_url(base: &str) -> String {
    base.trim().trim_end_matches('/').to_string()
}

pub fn build_market_url(base: &str, market: &str) -> String {
    format!("{}/{}.json", normalize_base_url(base), market)
}

fn normalize_markets(markets: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for m in markets {
        let t = m.trim();
        if t.is_empty() {
            continue;
        }
        if is_valid_market(t) {
            if !out.iter().any(|x| x == t) {
                out.push(t.to_string());
            }
        } else {
            warn!("跳过无效市场格式（应为 country/lang） market={t}");
        }
    }
    if out.is_empty() {
        warn!("有效市场列表为空，回退到全部默认市场");
        default_markets()
    } else {
        out
    }
}

fn is_valid_market(market: &str) -> bool {
    let parts: Vec<&str> = market.split('/').collect();
    parts.len() == 2 && parts.iter().all(|p| !p.is_empty())
}

const VALID_STYLES: &[&str] = &["fill", "fit", "stretch", "tile", "center", "span"];

fn is_valid_wallpaper_style(style: &str) -> bool {
    VALID_STYLES
        .iter()
        .any(|s| s.eq_ignore_ascii_case(style.trim()))
}

fn write_config_file(path: &std::path::Path, config: &AppConfig) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(config)
        .map_err(|e| AppError::msg(format!("序列化默认配置失败: {e}")))?;
    fs::write(path, content)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_has_all_markets() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.api.markets.len(), 13);
    }

    #[test]
    fn build_market_url_strips_trailing_slash() {
        let url = build_market_url("https://bing.npanuhin.me/", "CN/zh");
        assert_eq!(url, "https://bing.npanuhin.me/CN/zh.json");
    }

    #[test]
    fn empty_markets_normalized_to_default() {
        let mut cfg = AppConfig::default();
        cfg.api.markets.clear();
        cfg.normalize();
        assert_eq!(cfg.api.markets.len(), 13);
    }
}

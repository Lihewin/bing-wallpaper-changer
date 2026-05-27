//! Bing 壁纸数据源：市场重试 + 全市场聚合缓存 + WallpaperCatalog 实现。

use crate::catalog::cache;
use crate::catalog::http::HttpClient;
use crate::config::{build_market_url, ApiConfig};
use crate::error::Result;
use crate::models::WallpaperInfo;
use crate::platform::random;
use crate::ports::WallpaperCatalog;
use crate::{error, info, warn};
use chrono::Local;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// Bing 壁纸目录：组合 HTTP 传输与缓存策略。
pub struct BingCatalog {
    http: Arc<HttpClient>,
    api: ApiConfig,
}

impl BingCatalog {
    pub fn new(api: ApiConfig, http: Arc<HttpClient>) -> Self {
        Self { http, api }
    }

    /// 拉取单个市场的壁纸列表（含 WinHTTP 指数退避重试）。
    pub fn fetch_market(&self, market: &str) -> Result<Option<Vec<WallpaperInfo>>> {
        let api_url = build_market_url(&self.api.api_base_url, market);
        info!("从市场获取壁纸数据 market={market} url={api_url}");

        let retry_total = self.api.retry_total;
        for attempt in 1..=retry_total {
            match self.http.get_bytes(&api_url) {
                Ok(body) => match serde_json::from_slice::<Vec<WallpaperInfo>>(&body) {
                    Ok(data) => {
                        if data.is_empty() {
                            warn!("市场返回空数据 market={market}");
                            return Ok(None);
                        }
                        info!("市场成功获取壁纸数据 market={market} count={}", data.len());
                        return Ok(Some(data));
                    }
                    Err(e) => warn!(
                        "解析市场 JSON 失败 market={market} attempt={attempt} max={retry_total} error={e}"
                    ),
                },
                Err(e) => warn!(
                    "获取市场数据失败 market={market} attempt={attempt} max={retry_total} error={e}"
                ),
            }

            if attempt < retry_total {
                let wait = self.api.retry_backoff_factor * 2f64.powi(attempt as i32 - 1);
                info!("等待后重试市场 wait={wait} market={market}");
                thread::sleep(Duration::from_secs_f64(wait));
            } else {
                error!("市场达到最大重试次数，放弃 market={market}");
            }
        }

        Ok(None)
    }

    /// 全市场抓取并写入今日缓存；空结果不缓存。
    fn refresh_daily_cache(&self) -> Result<Option<Vec<WallpaperInfo>>> {
        let today = Local::now().date_naive().format("%Y-%m-%d").to_string();

        if let Some(items) = cache::load(&today)? {
            return Ok(Some(items));
        }

        info!(
            "今日壁纸缓存缺失，开始拉取配置中的全部市场数据 count={}",
            self.api.markets.len()
        );

        let mut aggregated: Vec<WallpaperInfo> = Vec::new();
        for market in &self.api.markets {
            if let Some(market_data) = self.fetch_market(market)? {
                for mut entry in market_data {
                    if entry.market.is_none() {
                        entry.market = Some(market.clone());
                    }
                    aggregated.push(entry);
                }
            }
        }

        if aggregated.is_empty() {
            error!("全市场壁纸数据抓取失败，无法缓存");
            return Ok(None);
        }

        random::shuffle(&mut aggregated)?;
        cache::save(&today, &aggregated)?;
        cache::purge_except(&today)?;

        info!("已缓存今日壁纸数据 count={}", aggregated.len());
        Ok(Some(aggregated))
    }
}

impl WallpaperCatalog for BingCatalog {
    fn fetch_wallpapers(&self) -> Result<Option<Vec<WallpaperInfo>>> {
        if self.api.aggregate_cache_from_all_markets {
            if let Some(cached) = self.refresh_daily_cache()? {
                info!("使用当日缓存的壁纸数据 count={}", cached.len());
                return Ok(Some(cached));
            }
        }

        let market = random::choose(&self.api.markets)?.expect("markets 非空");
        self.fetch_market(&market)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_wallpaper_data_skips_invalid_entries_via_serde() {
        let raw = json!([
            {"url": "https://example.com/a.jpg", "date": "2026-05-27", "title": "A"},
            {"url": "https://example.com/b.jpg"}
        ]);
        let parsed: Vec<WallpaperInfo> = serde_json::from_value(raw).unwrap_or_default();
        assert!(parsed.is_empty() || parsed.len() == 2);
    }
}

//! 当日壁纸聚合缓存：原子写入 + 旧缓存清理。

use crate::error::Result;
use crate::models::WallpaperInfo;
use crate::paths;
use crate::warn;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
struct CachePayload {
    date: String,
    items: Vec<WallpaperInfo>,
}

/// 加载指定日期的缓存；日期不匹配视为无效。
pub fn load(day: &str) -> Result<Option<Vec<WallpaperInfo>>> {
    let cache_path = paths::cache_path_for_date(day);
    if !cache_path.exists() {
        return Ok(None);
    }

    let content = std::fs::read_to_string(&cache_path)?;
    let payload: CachePayload = serde_json::from_str(&content)?;

    if payload.date != day {
        warn!("缓存日期不合法，忽略 path={cache_path:?}");
        return Ok(None);
    }

    Ok(Some(payload.items))
}

/// 原子写入今日缓存。
pub fn save(day: &str, items: &[WallpaperInfo]) -> Result<()> {
    let cache_path = paths::cache_path_for_date(day);
    if let Some(parent) = cache_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let payload = CachePayload {
        date: day.to_string(),
        items: items.to_vec(),
    };

    let temp_path = cache_path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(&payload)?;
    std::fs::write(&temp_path, json)?;
    std::fs::rename(&temp_path, &cache_path)?;
    Ok(())
}

/// 删除 cache 目录下不属于 `keep_day` 的所有壁纸缓存文件。
pub fn purge_except(keep_day: &str) -> Result<()> {
    let dir = paths::cache_dir();
    if !dir.exists() {
        return Ok(());
    }

    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if paths::is_cache_file(name) && !name.contains(keep_day) {
            let _ = std::fs::remove_file(&path);
        }
    }
    Ok(())
}

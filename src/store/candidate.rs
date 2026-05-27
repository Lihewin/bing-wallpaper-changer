//! 候选壁纸并行下载、分辨率筛选、按模式排序保留。

use crate::error::{AppError, Result};
use crate::info;
use crate::models::{WallpaperInfo, WallpaperMode};
use crate::platform::random;
use crate::ports::ImageFetcher;
use crate::vision::{decode_jpeg, score_image};
use crate::warn;
use std::sync::Arc;
use std::thread;

const SAMPLE_SIZE: usize = 4;

/// 通过分辨率校验并完成评分的内存候选。
#[derive(Debug, Clone)]
pub struct ScoredCandidate {
    pub bytes: Vec<u8>,
    pub info: WallpaperInfo,
    pub dark_score: f64,
    pub light_score: f64,
    pub brightness: f64,
}

/// 并行下载候选并按 `preferred_mode` 排序，保留前 `keep` 个。
pub fn download_and_rank<F>(
    fetcher: Arc<F>,
    list: &[WallpaperInfo],
    preferred_mode: WallpaperMode,
    desired: usize,
    min_width: u32,
    min_height: u32,
) -> Result<Vec<ScoredCandidate>>
where
    F: ImageFetcher + Send + Sync + 'static,
{
    if list.is_empty() {
        warn!("壁纸列表为空，无法下载");
        return Ok(Vec::new());
    }
    if list.len() < SAMPLE_SIZE {
        warn!(
            "壁纸列表较短，建议至少 {SAMPLE_SIZE} 张 count={}",
            list.len()
        );
    }

    let sample_count = list.len().min(SAMPLE_SIZE);
    let sampled: Vec<WallpaperInfo> = random::choose_multiple(list, sample_count)?;

    info!(
        "开始并行下载候选壁纸（仅内存） total={} selected={} mode={}",
        list.len(),
        sampled.len(),
        preferred_mode.as_str()
    );

    let handles: Vec<_> = sampled
        .into_iter()
        .map(|info| {
            let fetcher = Arc::clone(&fetcher);
            thread::spawn(move || fetch_and_score(fetcher, info, min_width, min_height))
        })
        .collect();

    let mut analyzed: Vec<ScoredCandidate> = Vec::new();
    for handle in handles {
        match handle.join() {
            Ok(Some(candidate)) => analyzed.push(candidate),
            Ok(None) => {}
            Err(_) => warn!("并行下载任务异常"),
        }
    }

    if analyzed.is_empty() {
        warn!("并行下载完成，但没有可用的壁纸候选");
        return Ok(Vec::new());
    }

    sort_by_mode(&mut analyzed, preferred_mode);

    let keep_target = if analyzed.len() >= 2 {
        desired.max(2)
    } else {
        desired.max(1)
    };
    let keep_count = analyzed.len().min(keep_target);
    analyzed.truncate(keep_count);

    info!(
        "根据模式保留壁纸候选（未选中候选仅驻留内存，已释放） mode={} kept={}",
        preferred_mode.as_str(),
        analyzed.len()
    );

    Ok(analyzed)
}

fn fetch_and_score<F>(
    fetcher: Arc<F>,
    info: WallpaperInfo,
    min_width: u32,
    min_height: u32,
) -> Option<ScoredCandidate>
where
    F: ImageFetcher + ?Sized,
{
    let url = info.url.clone();
    match fetcher.get_bytes(&url) {
        Ok(bytes) => match analyze(bytes, info, min_width, min_height) {
            Ok(candidate) => Some(candidate),
            Err(e) => {
                info!("候选下载或校验失败: {e}");
                None
            }
        },
        Err(e) => {
            info!("候选下载失败: {e}");
            None
        }
    }
}

fn analyze(
    bytes: Vec<u8>,
    info: WallpaperInfo,
    min_width: u32,
    min_height: u32,
) -> Result<ScoredCandidate> {
    let img = decode_jpeg(&bytes)?;
    info!("图片分辨率 width={} height={}", img.width, img.height);

    if img.width < min_width || img.height < min_height {
        warn!(
            "分辨率不满足要求 width={} height={} min_w={min_width} min_h={min_height}",
            img.width, img.height
        );
        return Err(AppError::msg("resolution too small"));
    }

    info!("分辨率满足要求 min_w={min_width} min_h={min_height}");

    let scores = score_image(&img);
    info!(
        "候选壁纸评分 dark={} light={} brightness={} fallback={} date={}",
        scores.dark_score, scores.light_score, scores.brightness, scores.used_fallback, info.date
    );

    Ok(ScoredCandidate {
        bytes,
        info,
        dark_score: scores.dark_score,
        light_score: scores.light_score,
        brightness: scores.brightness,
    })
}

fn sort_by_mode(candidates: &mut [ScoredCandidate], mode: WallpaperMode) {
    let cmp = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal);
    match mode {
        WallpaperMode::Dark => candidates
            .sort_by(|a, b| cmp(b.dark_score, a.dark_score).then(cmp(a.brightness, b.brightness))),
        WallpaperMode::Light => candidates.sort_by(|a, b| {
            cmp(b.light_score, a.light_score).then(cmp(b.brightness, a.brightness))
        }),
    }
}

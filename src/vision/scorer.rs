//! 壁纸适配度评分：OKLab 感知评分 + 旧版规则回退。

use crate::error::{AppError, Result};
use crate::vision::decode::RgbImage;
use crate::warn;

#[derive(Debug, Clone)]
pub struct ScoreResult {
    pub dark_score: f64,
    pub light_score: f64,
    pub brightness: f64,
    pub used_fallback: bool,
}

/// 对 RGB 图像评分，感知评分失败时自动回退到旧规则。
pub fn score_image(img: &RgbImage) -> ScoreResult {
    match score_perceptual(img) {
        Ok(result) => result,
        Err(e) => {
            warn!("感知色彩评分失败，回退到规则评分: {e}");
            score_legacy_fallback(img)
        }
    }
}

fn score_perceptual(img: &RgbImage) -> Result<ScoreResult> {
    let (w, h) = (img.width, img.height);
    if w == 0 || h == 0 {
        return Err(AppError::msg("empty image"));
    }

    let sample_step = ((w * h) / 250_000).max(1);
    let mut l_values: Vec<f64> = Vec::new();
    let mut center_l: Vec<f64> = Vec::new();
    let mut edge_l: Vec<f64> = Vec::new();
    let mut sat_sum = 0.0;
    let mut warm_sum = 0.0;
    let mut cool_sum = 0.0;
    let mut count = 0u64;

    let cx0 = (w as f64 * 0.25) as u32;
    let cx1 = (w as f64 * 0.75) as u32;
    let cy0 = (h as f64 * 0.25) as u32;
    let cy1 = (h as f64 * 0.75) as u32;

    for y in (0..h).step_by(sample_step as usize) {
        for x in (0..w).step_by(sample_step as usize) {
            let (pr, pg, pb) = img.get_pixel(x, y);
            let (l, _a, _b) = rgb_to_oklab(pr, pg, pb);
            let l_norm = (l + 0.5).clamp(0.0, 1.0);
            l_values.push(l_norm);

            let in_center = x >= cx0 && x <= cx1 && y >= cy0 && y <= cy1;
            if in_center {
                center_l.push(l_norm);
            } else {
                edge_l.push(l_norm);
            }

            let (r, g, b8) = (pr as f64 / 255.0, pg as f64 / 255.0, pb as f64 / 255.0);
            let max_c = r.max(g).max(b8);
            let min_c = r.min(g).min(b8);
            if max_c > 0.0 {
                sat_sum += (max_c - min_c) / max_c;
            }
            warm_sum += r + g * 0.5;
            cool_sum += b8 * 1.5;
            count += 1;
        }
    }

    if l_values.is_empty() {
        return Err(AppError::msg("no samples"));
    }

    l_values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p10 = percentile(&l_values, 0.10);
    let p50 = percentile(&l_values, 0.50);
    let p90 = percentile(&l_values, 0.90);

    let dark_ratio = l_values.iter().filter(|&&v| v < 0.30).count() as f64 / l_values.len() as f64;
    let bright_ratio =
        l_values.iter().filter(|&&v| v > 0.70).count() as f64 / l_values.len() as f64;

    let center_mean = mean(&center_l).unwrap_or(p50);
    let edge_mean = mean(&edge_l).unwrap_or(p50);
    let contrast = (p90 - p10).abs();
    let saturation = sat_sum / count as f64;
    let color_temp = (warm_sum - cool_sum) / (warm_sum + cool_sum + 1e-8);
    let brightness = p50;

    let dark_score = compose_dark_score(
        p10,
        p50,
        p90,
        dark_ratio,
        bright_ratio,
        center_mean,
        edge_mean,
        contrast,
        saturation,
        color_temp,
    );

    let light_score = compose_light_score(
        p10,
        p50,
        p90,
        dark_ratio,
        bright_ratio,
        center_mean,
        edge_mean,
        contrast,
        saturation,
        color_temp,
        dark_score,
    );

    Ok(ScoreResult {
        dark_score,
        light_score,
        brightness,
        used_fallback: false,
    })
}

#[allow(clippy::too_many_arguments)]
fn compose_dark_score(
    p10: f64,
    p50: f64,
    p90: f64,
    dark_ratio: f64,
    bright_ratio: f64,
    center_mean: f64,
    edge_mean: f64,
    contrast: f64,
    saturation: f64,
    color_temp: f64,
) -> f64 {
    let mut score = 0.0;
    score += 0.22 * (1.0 - p50).clamp(0.0, 1.0) * 100.0;
    score += 0.15 * (1.0 - p10).clamp(0.0, 1.0) * 100.0;
    score += 0.10 * dark_ratio.clamp(0.0, 1.0) * 100.0;
    score += 0.08 * (1.0 - bright_ratio).clamp(0.0, 1.0) * 100.0;

    let optimal_contrast = 0.35;
    let contrast_fit =
        (1.0 - ((contrast - optimal_contrast).abs() / optimal_contrast)).clamp(0.0, 1.0);
    score += 0.12 * contrast_fit * 100.0;

    score += 0.10 * (1.0 - saturation / 0.6).clamp(0.0, 1.0) * 100.0;

    if color_temp < 0.0 {
        score += 0.08 * 100.0;
    } else {
        score += 0.08 * (1.0 - color_temp).clamp(0.0, 1.0) * 50.0;
    }

    if center_mean < edge_mean {
        score += 0.10 * ((edge_mean - center_mean) / 0.3).clamp(0.0, 1.0) * 100.0;
    }

    if p90 < 0.85 {
        score += 0.05 * 100.0;
    }

    score.clamp(0.0, 100.0)
}

#[allow(clippy::too_many_arguments)]
fn compose_light_score(
    _p10: f64,
    p50: f64,
    p90: f64,
    dark_ratio: f64,
    bright_ratio: f64,
    center_mean: f64,
    edge_mean: f64,
    contrast: f64,
    saturation: f64,
    color_temp: f64,
    dark_score: f64,
) -> f64 {
    let mut score = 0.0;
    score += 0.25 * p50.clamp(0.0, 1.0) * 100.0;
    score += 0.15 * p90.clamp(0.0, 1.0) * 100.0;
    score += 0.12 * bright_ratio.clamp(0.0, 1.0) * 100.0;
    score += 0.10 * (1.0 - dark_ratio).clamp(0.0, 1.0) * 100.0;

    let contrast_fit = (contrast / 0.5).clamp(0.0, 1.0);
    score += 0.10 * contrast_fit * 100.0;
    score += 0.08 * (saturation / 0.5).clamp(0.0, 1.0) * 100.0;

    if color_temp > 0.0 {
        score += 0.08 * color_temp.clamp(0.0, 1.0) * 100.0;
    }

    if center_mean > edge_mean {
        score += 0.07 * ((center_mean - edge_mean) / 0.3).clamp(0.0, 1.0) * 100.0;
    }

    let legacy_component = (100.0 - dark_score) * 0.15;
    score += legacy_component;

    score.clamp(0.0, 100.0)
}

fn score_legacy_fallback(img: &RgbImage) -> ScoreResult {
    let features = LegacyFeatures::from_image(img);
    let dark_score = LegacyScorer::calculate_dark_score(&features);
    let light_score = LegacyScorer::calculate_light_score(&features, dark_score);

    ScoreResult {
        dark_score,
        light_score,
        brightness: features.brightness,
        used_fallback: true,
    }
}

/// OKLab conversion (Björn Ottosson)，sRGB 输入 0-255。
fn rgb_to_oklab(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let r = srgb_to_linear(r as f64 / 255.0);
    let g = srgb_to_linear(g as f64 / 255.0);
    let b = srgb_to_linear(b as f64 / 255.0);

    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;

    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();

    let l_ok = 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_;
    let a = 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_;
    let b_ok = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_;

    (l_ok, a, b_ok)
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn mean(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        None
    } else {
        Some(values.iter().sum::<f64>() / values.len() as f64)
    }
}

struct LegacyFeatures {
    brightness: f64,
    dark_pixel_ratio: f64,
    contrast: f64,
    saturation: f64,
    color_temperature: f64,
    low_light_ratio: f64,
    high_light_ratio: f64,
}

impl LegacyFeatures {
    fn from_image(img: &RgbImage) -> Self {
        let (w, h) = (img.width, img.height);
        let step = ((w * h) / 100_000).max(1) as usize;
        let mut brightness_vals = Vec::new();
        let mut sat_sum = 0.0;
        let mut warm = 0.0;
        let mut cool = 0.0;
        let mut count = 0u64;

        for y in (0..h as usize).step_by(step) {
            for x in (0..w as usize).step_by(step) {
                let (pr, pg, pb) = img.get_pixel(x as u32, y as u32);
                let r = pr as f64 / 255.0;
                let g = pg as f64 / 255.0;
                let b = pb as f64 / 255.0;
                let lum = 0.299 * r + 0.587 * g + 0.114 * b;
                brightness_vals.push(lum);

                let max_c = r.max(g).max(b);
                let min_c = r.min(g).min(b);
                if max_c > 0.0 {
                    sat_sum += (max_c - min_c) / max_c;
                }
                warm += r + g * 0.5;
                cool += b * 1.5;
                count += 1;
            }
        }

        let brightness = brightness_vals.iter().sum::<f64>() / brightness_vals.len() as f64;
        let dark_pixel_ratio = brightness_vals.iter().filter(|&&v| v < 0.3).count() as f64
            / brightness_vals.len() as f64;

        let mean_b = brightness;
        let variance = brightness_vals
            .iter()
            .map(|v| (v - mean_b).powi(2))
            .sum::<f64>()
            / brightness_vals.len() as f64;
        let contrast = variance.sqrt();
        let saturation = sat_sum / count as f64;
        let color_temperature = (warm - cool) / (warm + cool + 1e-8);

        let mut hist = [0usize; 10];
        for v in &brightness_vals {
            let bin = ((*v).clamp(0.0, 0.999) * 10.0) as usize;
            hist[bin] += 1;
        }
        let total = brightness_vals.len() as f64;
        let low_light_ratio = (hist[0] + hist[1] + hist[2]) as f64 / total;
        let high_light_ratio = (hist[7] + hist[8] + hist[9]) as f64 / total;

        Self {
            brightness,
            dark_pixel_ratio,
            contrast,
            saturation,
            color_temperature,
            low_light_ratio,
            high_light_ratio,
        }
    }
}

struct LegacyScorer;

impl LegacyScorer {
    const BRIGHTNESS_THRESHOLD: f64 = 0.35;
    const DARK_PIXEL_RATIO_THRESHOLD: f64 = 0.5;
    const CONTRAST_MIN: f64 = 0.15;
    const CONTRAST_MAX: f64 = 0.7;
    const SATURATION_THRESHOLD: f64 = 0.6;

    fn calculate_dark_score(f: &LegacyFeatures) -> f64 {
        let mut scores = [0.0; 6];
        let mut weights = [0.0; 6];

        if f.brightness < Self::BRIGHTNESS_THRESHOLD {
            scores[0] = 100.0 * (1.0 - f.brightness / Self::BRIGHTNESS_THRESHOLD);
        } else {
            scores[0] = (100.0
                * (1.0
                    - (f.brightness - Self::BRIGHTNESS_THRESHOLD)
                        / (1.0 - Self::BRIGHTNESS_THRESHOLD))
                * 0.3)
                .max(0.0);
        }
        weights[0] = 0.30;

        if f.dark_pixel_ratio >= Self::DARK_PIXEL_RATIO_THRESHOLD {
            scores[1] = 100.0;
        } else {
            scores[1] = 100.0 * (f.dark_pixel_ratio / Self::DARK_PIXEL_RATIO_THRESHOLD);
        }
        weights[1] = 0.20;

        if f.contrast >= Self::CONTRAST_MIN && f.contrast <= Self::CONTRAST_MAX {
            let optimal = (Self::CONTRAST_MIN + Self::CONTRAST_MAX) / 2.0;
            scores[2] = 100.0 * (1.0 - (f.contrast - optimal).abs() / optimal);
        } else if f.contrast < Self::CONTRAST_MIN {
            scores[2] = 100.0 * (f.contrast / Self::CONTRAST_MIN) * 0.7;
        } else {
            scores[2] = (100.0
                * (1.0 - (f.contrast - Self::CONTRAST_MAX) / (1.0 - Self::CONTRAST_MAX))
                * 0.5)
                .max(0.0);
        }
        weights[2] = 0.15;

        if f.saturation < Self::SATURATION_THRESHOLD {
            scores[3] = 100.0;
        } else {
            scores[3] = (100.0
                * (1.0
                    - (f.saturation - Self::SATURATION_THRESHOLD)
                        / (1.0 - Self::SATURATION_THRESHOLD)))
                .max(0.0);
        }
        weights[3] = 0.15;

        scores[4] = if f.color_temperature < 0.0 {
            100.0
        } else {
            (100.0 * (1.0 - f.color_temperature)).max(50.0)
        };
        weights[4] = 0.10;

        scores[5] = if f.low_light_ratio > 0.5 && f.high_light_ratio < 0.2 {
            100.0
        } else {
            100.0 * (f.low_light_ratio * 0.7 + (1.0 - f.high_light_ratio) * 0.3)
        };
        weights[5] = 0.10;

        scores.iter().zip(weights.iter()).map(|(s, w)| s * w).sum()
    }

    fn calculate_light_score(f: &LegacyFeatures, dark_score: f64) -> f64 {
        let base = (100.0 - dark_score).clamp(0.0, 100.0);
        let brightness_component = (f.brightness * 100.0).clamp(0.0, 100.0);
        let light_area = ((1.0 - f.dark_pixel_ratio) * 100.0).clamp(0.0, 100.0);
        (0.5 * base + 0.3 * brightness_component + 0.2 * light_area).clamp(0.0, 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_image_scores_higher_for_dark() {
        let dark = RgbImage::solid((10, 10, 20), 64, 64);
        let light = RgbImage::solid((240, 240, 245), 64, 64);
        let dark_result = score_image(&dark);
        let light_result = score_image(&light);
        assert!(dark_result.dark_score > light_result.dark_score);
        assert!(light_result.light_score > dark_result.light_score);
    }
}

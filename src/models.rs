//! 领域模型：壁纸元数据、模式枚举、昼夜窗口。

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallpaperInfo {
    pub url: String,
    pub date: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub copyright: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub bing_url: Option<String>,
    #[serde(default)]
    pub market: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperMode {
    Light,
    Dark,
}

impl WallpaperMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// 当日日出/日落窗口及当前是否处于白天。
#[derive(Debug, Clone, Copy)]
pub struct DaylightWindow {
    pub is_daytime: bool,
    pub sunrise: DateTime<FixedOffset>,
    pub sunset: DateTime<FixedOffset>,
}

impl DaylightWindow {
    pub fn preferred_mode(&self) -> WallpaperMode {
        if self.is_daytime {
            WallpaperMode::Light
        } else {
            WallpaperMode::Dark
        }
    }
}

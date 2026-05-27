//! Bing Wallpaper Changer 库入口。
//!
//! - `app` —— 编排器（同步流程）
//! - `ports` —— 业务边界 trait
//! - `catalog/store/desktop/vision/platform` —— 各域具体实现
//! - `config/paths/models/error/logging/daylight` —— 通用支撑

pub mod app;
pub mod catalog;
pub mod config;
pub mod daylight;
pub mod desktop;
pub mod error;
pub mod logging;
pub mod models;
pub mod paths;
pub mod platform;
pub mod ports;
pub mod store;
pub mod vision;

#[cfg(test)]
pub mod test_support;

pub use logging::write as log_write;

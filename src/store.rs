//! 壁纸落盘与候选下载：current/next 状态机。

pub mod candidate;
pub mod persist;
mod service;

pub use service::ImageStore;

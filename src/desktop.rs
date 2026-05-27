//! 桌面与锁屏壁纸应用：SPI、注册表、WinRT。

mod lock_screen;
mod service;
pub mod wallpaper;

pub use service::DesktopService;

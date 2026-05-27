#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use bing_wallpaper_changer::app::BingWallpaperChanger;
use bing_wallpaper_changer::config::AppConfig;
use bing_wallpaper_changer::paths;
use bing_wallpaper_changer::{error, info};

fn init_logging() -> bing_wallpaper_changer::error::Result<()> {
    let log_path = paths::log_file_path();
    bing_wallpaper_changer::logging::init(log_path.clone())?;

    info!("================================================================================");
    info!("Bing Wallpaper Changer v2.0 (Rust) 启动");
    info!("日志文件: {log_path:?}");
    info!("================================================================================");
    Ok(())
}

fn main() {
    bing_wallpaper_changer::vision::init_com();
    let _ = init_logging();

    let exit_code = match run() {
        Ok(true) => {
            info!("壁纸更换流程成功完成");
            0
        }
        Ok(false) => {
            error!("壁纸更换流程失败");
            1
        }
        Err(e) => {
            error!("程序发生未处理的异常: {e}");
            1
        }
    };

    info!("================================================================================");
    info!("程序退出");
    info!("================================================================================");

    std::process::exit(exit_code);
}

fn run() -> bing_wallpaper_changer::error::Result<bool> {
    let config = AppConfig::load()?;
    let changer = BingWallpaperChanger::new(config)?;
    changer.change_wallpaper()
}

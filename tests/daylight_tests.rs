use bing_wallpaper_changer::config::LocationConfig;
use bing_wallpaper_changer::daylight::DaylightService;
use chrono::NaiveDate;

#[test]
fn sunrise_before_sunset_summer() {
    let svc = DaylightService::from_config(&LocationConfig::default());
    let date = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
    let (sunrise, sunset) = svc.get_sunrise_sunset(date);
    assert!(sunrise < sunset);
}

#[test]
fn sunrise_before_sunset_winter() {
    let svc = DaylightService::from_config(&LocationConfig::default());
    let date = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let (sunrise, sunset) = svc.get_sunrise_sunset(date);
    assert!(sunrise < sunset);
}

//! 基于地理位置的日出/日落计算与昼夜判断（NOAA 算法）。

use crate::config::LocationConfig;
use crate::info;
use crate::models::DaylightWindow;
use crate::ports::DaylightProvider;
use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, Offset, TimeZone, Utc};

pub struct DaylightService {
    location: LocationConfig,
}

impl DaylightService {
    pub fn new(location: LocationConfig) -> Self {
        Self { location }
    }

    pub fn from_config(loc: &LocationConfig) -> Self {
        Self::new(loc.clone())
    }

    pub fn get_sunrise_sunset(
        &self,
        target_date: NaiveDate,
    ) -> (DateTime<FixedOffset>, DateTime<FixedOffset>) {
        let timezone = self.location.timezone();
        let day_of_year = target_date.ordinal() as f64;
        let gamma = 2.0 * std::f64::consts::PI / 365.0 * (day_of_year - 1.0 + 0.5);

        let eq_time = 229.18
            * (0.000075 + 0.001868 * gamma.cos()
                - 0.032077 * gamma.sin()
                - 0.014615 * (2.0 * gamma).cos()
                - 0.040849 * (2.0 * gamma).sin());

        let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
            - 0.006758 * (2.0 * gamma).cos()
            + 0.000907 * (2.0 * gamma).sin()
            - 0.002697 * (3.0 * gamma).cos()
            + 0.00148 * (3.0 * gamma).sin();

        let lat_rad = self.location.latitude.to_radians();
        let cos_zenith = (90.833_f64).to_radians().cos();

        let mut cos_h = (cos_zenith - lat_rad.sin() * decl.sin()) / (lat_rad.cos() * decl.cos());
        cos_h = cos_h.clamp(-1.0, 1.0);
        let hour_angle = cos_h.acos();

        let tz_minutes = timezone.fix().local_minus_utc() as f64 / 60.0;
        let longitude = self.location.longitude;

        let sunrise_minutes =
            720.0 - 4.0 * (longitude + hour_angle.to_degrees()) - eq_time + tz_minutes;
        let sunset_minutes =
            720.0 - 4.0 * (longitude - hour_angle.to_degrees()) - eq_time + tz_minutes;

        let base = timezone
            .from_local_datetime(&target_date.and_hms_opt(0, 0, 0).expect("midnight"))
            .single()
            .expect("valid local datetime");

        let sunrise = base + chrono::Duration::minutes(sunrise_minutes as i64);
        let sunset = base + chrono::Duration::minutes(sunset_minutes as i64);

        (sunrise, sunset)
    }

    pub fn evaluate_period(&self, moment: Option<DateTime<FixedOffset>>) -> DaylightWindow {
        let timezone = self.location.timezone();
        let now = moment.unwrap_or_else(|| Utc::now().with_timezone(&timezone));
        let (sunrise, sunset) = self.get_sunrise_sunset(now.date_naive());
        let is_daytime = sunrise <= now && now < sunset;

        info!(
            "日照评估: now={} sunrise={} sunset={} daytime={is_daytime}",
            now.format("%Y-%m-%d %H:%M:%S"),
            sunrise.format("%Y-%m-%d %H:%M:%S"),
            sunset.format("%Y-%m-%d %H:%M:%S")
        );

        DaylightWindow {
            is_daytime,
            sunrise,
            sunset,
        }
    }
}

impl DaylightProvider for DaylightService {
    fn evaluate(&self, moment: Option<DateTime<FixedOffset>>) -> DaylightWindow {
        self.evaluate_period(moment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn sunrise_before_sunset() {
        let svc = DaylightService::from_config(&LocationConfig::default());
        let date = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let (sunrise, sunset) = svc.get_sunrise_sunset(date);
        assert!(sunrise < sunset);
    }
}

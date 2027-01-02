use bevy::prelude::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::ops::AddAssign;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// UTC timestamp used by the simulation clock.
///
/// `chrono` 0.4 is unmaintained (RUSTSEC-2026-0543) and has no patched
/// release. This type keeps the previous `timestamp_millis` / serde RFC 3339
/// surface using the standard library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UtcDateTime {
    unix_nanos: i128,
}

impl UtcDateTime {
    pub fn now() -> Self {
        Self {
            unix_nanos: unix_nanos_now(),
        }
    }

    pub fn from_timestamp(secs: i64, nsecs: u32) -> Option<Self> {
        if nsecs >= 1_000_000_000 {
            return None;
        }
        Some(Self {
            unix_nanos: i128::from(secs) * 1_000_000_000 + i128::from(nsecs),
        })
    }

    pub fn timestamp(&self) -> i64 {
        self.unix_nanos.div_euclid(1_000_000_000) as i64
    }

    pub fn timestamp_millis(&self) -> i64 {
        self.unix_nanos.div_euclid(1_000_000) as i64
    }

    pub fn timestamp_nanos_opt(&self) -> Option<i64> {
        i64::try_from(self.unix_nanos).ok()
    }

    fn civil(&self) -> CivilUtc {
        civil_from_unix_nanos(self.unix_nanos)
    }

    fn rfc3339(&self) -> String {
        let civil = self.civil();
        if civil.nanos == 0 {
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
                civil.year, civil.month, civil.day, civil.hour, civil.minute, civil.second
            )
        } else {
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:09}Z",
                civil.year,
                civil.month,
                civil.day,
                civil.hour,
                civil.minute,
                civil.second,
                civil.nanos
            )
        }
    }

    fn parse_rfc3339(value: &str) -> Option<Self> {
        let value = value.strip_suffix('Z')?;
        let (date, time) = value.split_once('T')?;
        let mut date_parts = date.split('-');
        let year: i32 = date_parts.next()?.parse().ok()?;
        let month: u32 = date_parts.next()?.parse().ok()?;
        let day: u32 = date_parts.next()?.parse().ok()?;
        if date_parts.next().is_some() {
            return None;
        }
        let (hms, frac) = match time.split_once('.') {
            Some((hms, frac)) => (hms, frac),
            None => (time, ""),
        };
        let mut time_parts = hms.split(':');
        let hour: u32 = time_parts.next()?.parse().ok()?;
        let minute: u32 = time_parts.next()?.parse().ok()?;
        let second: u32 = time_parts.next()?.parse().ok()?;
        if time_parts.next().is_some() {
            return None;
        }
        let nanos = if frac.is_empty() {
            0
        } else if frac.len() > 9 || !frac.chars().all(|c| c.is_ascii_digit()) {
            return None;
        } else {
            let mut digits = frac.to_string();
            while digits.len() < 9 {
                digits.push('0');
            }
            digits.parse().ok()?
        };
        let days = days_from_civil(year, month, day)?;
        let secs = i64::from(days) * 86_400
            + i64::from(hour) * 3_600
            + i64::from(minute) * 60
            + i64::from(second);
        Self::from_timestamp(secs, nanos)
    }
}

impl Default for UtcDateTime {
    fn default() -> Self {
        Self::now()
    }
}

impl fmt::Display for UtcDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let civil = self.civil();
        if civil.nanos == 0 {
            write!(
                f,
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
                civil.year, civil.month, civil.day, civil.hour, civil.minute, civil.second
            )
        } else {
            write!(
                f,
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:09} UTC",
                civil.year,
                civil.month,
                civil.day,
                civil.hour,
                civil.minute,
                civil.second,
                civil.nanos
            )
        }
    }
}

impl AddAssign<Duration> for UtcDateTime {
    fn add_assign(&mut self, duration: Duration) {
        self.unix_nanos += duration.as_nanos() as i128;
    }
}

impl Serialize for UtcDateTime {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.rfc3339())
    }
}

impl<'de> Deserialize<'de> for UtcDateTime {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse_rfc3339(&value)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid UTC timestamp: {value}")))
    }
}

pub fn unix_seconds_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub fn unix_millis_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn unix_nanos_now() -> i128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as i128)
        .unwrap_or(0)
}

pub fn format_unix_seconds(timestamp: u64) -> String {
    let dt = UtcDateTime::from_timestamp(timestamp as i64, 0).unwrap_or_else(UtcDateTime::now);
    let civil = dt.civil();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        civil.year, civil.month, civil.day, civil.hour, civil.minute, civil.second
    )
}

struct CivilUtc {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    nanos: u32,
}

fn civil_from_unix_nanos(unix_nanos: i128) -> CivilUtc {
    let secs = unix_nanos.div_euclid(1_000_000_000);
    let nanos = unix_nanos.rem_euclid(1_000_000_000) as u32;
    let days = secs.div_euclid(86_400) as i32;
    let sod = secs.rem_euclid(86_400) as u32;
    let (year, month, day) = civil_from_days(days);
    CivilUtc {
        year,
        month,
        day,
        hour: sod / 3_600,
        minute: (sod % 3_600) / 60,
        second: sod % 60,
        nanos,
    }
}

// Howard Hinnant's civil-from-days conversion, public domain.
fn civil_from_days(days: i32) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i32 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}

fn days_from_civil(year: i32, month: u32, day: u32) -> Option<i32> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u32;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe as i32 - 719_468)
}

#[derive(Resource, Clone, Debug, Serialize, Deserialize)]
pub struct SimClock {
    pub tick_scale: TickScale,
    pub now: UtcDateTime,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum TickScale {
    RealTime,
    Seconds(u64),
    Days(u16),
    Years(u8),
}

impl SimClock {
    pub fn advance(&self) -> Duration {
        match self.tick_scale {
            TickScale::RealTime => Duration::from_millis(16),
            TickScale::Seconds(s) => Duration::from_secs(s),
            TickScale::Days(d) => Duration::from_secs(86_400 * d as u64),
            TickScale::Years(y) => Duration::from_secs(31_557_600 * y.min(10) as u64),
        }
    }

    pub fn advance_time(&mut self) {
        let duration = self.advance();
        self.now += duration;
    }

    pub fn get_scale_display(&self) -> String {
        match self.tick_scale {
            TickScale::RealTime => "Real Time".to_string(),
            TickScale::Seconds(s) => format!("{}s", s),
            TickScale::Days(d) => format!("{}d", d),
            TickScale::Years(y) => format!("{}y", y),
        }
    }

    pub fn get_simulation_speed(&self) -> f64 {
        match self.tick_scale {
            TickScale::RealTime => 1.0,
            TickScale::Seconds(s) => s as f64,
            TickScale::Days(d) => (d as f64) * 86_400.0,
            TickScale::Years(y) => (y as f64) * 31_557_600.0,
        }
    }

    pub fn is_paused(&self) -> bool {
        matches!(self.tick_scale, TickScale::RealTime)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_datetime_serde_round_trip() {
        let original = UtcDateTime::from_timestamp(1_704_067_200, 123_000_000).unwrap();
        let encoded = serde_json::to_string(&original).unwrap();
        let decoded: UtcDateTime = serde_json::from_str(&encoded).unwrap();
        assert_eq!(original, decoded);
    }

    #[test]
    fn format_unix_seconds_matches_known_utc() {
        assert_eq!(format_unix_seconds(0), "1970-01-01 00:00:00");
        assert_eq!(format_unix_seconds(1_704_067_200), "2024-01-01 00:00:00");
    }
}

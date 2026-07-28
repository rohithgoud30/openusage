use anyhow::{bail, Context, Result};

use crate::settings::{ResetTimes, TimeFormat};

pub fn parse_rfc3339_utc(value: &str) -> Result<i64> {
    let bytes = value.as_bytes();
    if bytes.len() != 24
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes[19] != b'.'
        || bytes[23] != b'Z'
    {
        bail!("timestamp must use YYYY-MM-DDTHH:MM:SS.sssZ");
    }

    let year = parse_digits(value, 0, 4, "year")? as i64;
    let month = parse_digits(value, 5, 7, "month")?;
    let day = parse_digits(value, 8, 10, "day")?;
    let hour = parse_digits(value, 11, 13, "hour")?;
    let minute = parse_digits(value, 14, 16, "minute")?;
    let second = parse_digits(value, 17, 19, "second")?;
    let _millisecond = parse_digits(value, 20, 23, "millisecond")?;

    if !(1..=12).contains(&month) {
        bail!("timestamp month is out of range");
    }
    let max_day = days_in_month(year, month);
    if day == 0 || day > max_day {
        bail!("timestamp day is out of range");
    }
    if hour > 23 || minute > 59 || second > 59 {
        bail!("timestamp time is out of range");
    }

    Ok(days_from_civil(year, month, day) * 86_400
        + i64::from(hour) * 3_600
        + i64::from(minute) * 60
        + i64::from(second))
}

pub fn format_relative(target_epoch_secs: i64, now_epoch_secs: i64) -> String {
    let delta = target_epoch_secs.saturating_sub(now_epoch_secs);
    if delta <= 0 {
        return "resets now".to_owned();
    }
    if delta < 60 {
        return "resets in <1m".to_owned();
    }

    let total_minutes = delta / 60;
    let hours = total_minutes / 60;
    let minutes = total_minutes % 60;
    if hours == 0 {
        format!("resets in {minutes}m")
    } else {
        format!("resets in {hours}h {minutes}m")
    }
}

pub fn format_reset_in(target_epoch_secs: i64, now_epoch_secs: i64) -> String {
    let delta = target_epoch_secs.saturating_sub(now_epoch_secs);
    if delta <= 0 {
        return "Resets now".to_owned();
    }
    if delta < 60 {
        return "Resets in <1m".to_owned();
    }

    let total_minutes = delta / 60;
    let total_hours = total_minutes / 60;
    let minutes = total_minutes % 60;
    let days = total_hours / 24;
    let hours = total_hours % 24;
    if days > 0 {
        format!("Resets in {days}d {hours}h")
    } else if total_hours > 0 && minutes > 0 {
        format!("Resets in {total_hours}h {minutes}m")
    } else if total_hours > 0 {
        format!("Resets in {total_hours}h")
    } else {
        format!("Resets in {minutes}m")
    }
}

pub fn format_reset(
    target_epoch_secs: i64,
    now_epoch_secs: i64,
    reset_times: ResetTimes,
    time_format: TimeFormat,
) -> String {
    match reset_times {
        ResetTimes::Countdown => format_reset_in(target_epoch_secs, now_epoch_secs),
        ResetTimes::ExactTime => format_absolute_reset(target_epoch_secs, time_format),
    }
}

pub fn format_absolute_reset(target_epoch_secs: i64, time_format: TimeFormat) -> String {
    let days = target_epoch_secs.div_euclid(86_400);
    let seconds = target_epoch_secs.rem_euclid(86_400);
    let (_, month, day) = civil_from_days(days);
    let hour = seconds / 3_600;
    let minute = seconds % 3_600 / 60;
    let month = month_name(month);

    match time_format {
        TimeFormat::TwentyFourHour => {
            format!("Resets {month} {day} at {hour:02}:{minute:02}")
        }
        TimeFormat::TwelveHour | TimeFormat::System => {
            let suffix = if hour < 12 { "AM" } else { "PM" };
            let twelve_hour = match hour % 12 {
                0 => 12,
                value => value,
            };
            format!("Resets {month} {day} at {twelve_hour}:{minute:02} {suffix}")
        }
    }
}

fn parse_digits(value: &str, start: usize, end: usize, field: &str) -> Result<u32> {
    let part = value
        .get(start..end)
        .with_context(|| format!("timestamp is missing its {field}"))?;
    if !part.bytes().all(|byte| byte.is_ascii_digit()) {
        bail!("timestamp {field} must contain only digits");
    }
    part.parse::<u32>()
        .with_context(|| format!("timestamp {field} is invalid"))
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let adjusted_month = (i64::from(month) + 9) % 12;
    let day_of_year = (153 * adjusted_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

fn month_name(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "Unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        civil_from_days, format_absolute_reset, format_relative, format_reset, format_reset_in,
        parse_rfc3339_utc,
    };
    use crate::settings::{ResetTimes, TimeFormat};

    #[test]
    fn parses_fixture_timestamp() {
        // Independently verified with:
        // date -u -d '2026-07-27T20:00:00Z' +%s
        assert_eq!(
            parse_rfc3339_utc("2026-07-27T20:00:00.000Z").ok(),
            Some(1_785_182_400)
        );
    }

    #[test]
    fn rejects_invalid_fixed_shape_and_calendar_values() {
        assert!(parse_rfc3339_utc("2026-07-27T20:00:00Z").is_err());
        assert!(parse_rfc3339_utc("2026-02-29T20:00:00.000Z").is_err());
        assert!(parse_rfc3339_utc("2026-07-27T24:00:00.000Z").is_err());
        assert!(parse_rfc3339_utc("2026-07-27T20:00:00.00+00").is_err());
    }

    #[test]
    fn formats_relative_reset_without_negative_durations() {
        assert_eq!(format_relative(11_532, 10_000), "resets in 25m");
        assert_eq!(format_relative(21_520, 10_000), "resets in 3h 12m");
        assert_eq!(format_relative(10_059, 10_000), "resets in <1m");
        assert_eq!(format_relative(10_000, 10_000), "resets now");
        assert_eq!(format_relative(9_000, 10_000), "resets now");
    }

    #[test]
    fn formats_dedicated_reset_labels_at_each_granularity() {
        let now = 10_000;
        assert_eq!(format_reset_in(now + 59, now), "Resets in <1m");
        assert_eq!(format_reset_in(now + 12 * 60, now), "Resets in 12m");
        assert_eq!(format_reset_in(now + 5 * 3_600, now), "Resets in 5h");
        assert_eq!(
            format_reset_in(now + 5 * 3_600 + 12 * 60, now),
            "Resets in 5h 12m"
        );
        assert_eq!(
            format_reset_in(now + 30 * 3_600 + 45 * 60, now),
            "Resets in 1d 6h"
        );
        assert_eq!(format_reset_in(now + 24 * 3_600, now), "Resets in 1d 0h");
        assert_eq!(format_reset_in(now, now), "Resets now");
        assert_eq!(format_reset_in(now - 1, now), "Resets now");
    }

    #[test]
    fn countdown_mode_keeps_existing_output() {
        assert_eq!(
            format_reset(
                10_000 + 5 * 3_600 + 12 * 60,
                10_000,
                ResetTimes::Countdown,
                TimeFormat::TwentyFourHour,
            ),
            "Resets in 5h 12m"
        );
    }

    #[test]
    fn exact_time_formats_known_utc_instants_in_both_hour_cycles() {
        let afternoon = parse_rfc3339_utc("2026-08-04T15:21:00.000Z")
            .unwrap_or_else(|error| panic!("known timestamp must parse: {error}"));
        assert_eq!(
            format_absolute_reset(afternoon, TimeFormat::TwelveHour),
            "Resets Aug 4 at 3:21 PM"
        );
        assert_eq!(
            format_absolute_reset(afternoon, TimeFormat::TwentyFourHour),
            "Resets Aug 4 at 15:21"
        );

        let midnight = parse_rfc3339_utc("2000-02-29T00:05:00.000Z")
            .unwrap_or_else(|error| panic!("known timestamp must parse: {error}"));
        assert_eq!(
            format_absolute_reset(midnight, TimeFormat::System),
            "Resets Feb 29 at 12:05 AM"
        );
    }

    #[test]
    fn civil_inverse_round_trips_parsed_known_dates() {
        for timestamp in [
            "1970-01-01T00:00:00.000Z",
            "2000-02-29T23:59:59.000Z",
            "2026-08-04T15:21:00.000Z",
        ] {
            let epoch = parse_rfc3339_utc(timestamp)
                .unwrap_or_else(|error| panic!("known timestamp must parse: {error}"));
            let (year, month, day) = civil_from_days(epoch.div_euclid(86_400));
            assert_eq!(format!("{year:04}-{month:02}-{day:02}"), &timestamp[..10]);
        }
    }
}

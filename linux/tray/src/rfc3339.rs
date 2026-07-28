use anyhow::{bail, Context, Result};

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

#[cfg(test)]
mod tests {
    use super::{format_relative, format_reset_in, parse_rfc3339_utc};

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
}

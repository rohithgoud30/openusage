pub(super) fn format_compact_dollars(value: f64) -> String {
    if !value.is_finite() {
        return "$—".to_owned();
    }

    let magnitude = value.abs();
    if magnitude < 1_000.0 {
        return format!("${}", grouped_integer(value));
    }

    format!("${}", compact_magnitude(value))
}

pub(in crate::ui) fn format_row_dollars(value: f64) -> String {
    if !value.is_finite() {
        return "$—".to_owned();
    }
    if value.abs() < 1_000.0 {
        format!("${value:.2}")
    } else {
        format!("${}", compact_magnitude(value))
    }
}

pub(in crate::ui) fn format_compact_tokens(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    if value.abs() < 1_000.0 {
        grouped_integer(value)
    } else {
        compact_magnitude(value)
    }
}

pub(super) fn format_scaled_tokens(value: f64) -> (String, &'static str) {
    let magnitude = value.abs();
    if magnitude >= 1_000_000_000.0 {
        (compact_scaled(value / 1_000_000_000.0), "billion")
    } else if magnitude >= 1_000_000.0 {
        (compact_scaled(value / 1_000_000.0), "million")
    } else if magnitude >= 1_000.0 {
        (compact_scaled(value / 1_000.0), "thousand")
    } else {
        (grouped_integer(value), "tokens")
    }
}

pub(super) fn format_full_dollars(value: f64) -> String {
    if !value.is_finite() {
        return "$—".to_owned();
    }

    let fixed = format!("{value:.2}");
    let (integer, fraction) = fixed.split_once('.').unwrap_or((&fixed, "00"));
    format!("${}.{}", group_digits(integer), fraction)
}

fn grouped_integer(value: f64) -> String {
    let rounded = if value.abs() < 0.5 { 0.0 } else { value };
    group_digits(&format!("{rounded:.0}"))
}

fn compact_magnitude(value: f64) -> String {
    let magnitude = value.abs();
    let (divisor, suffix) = if magnitude >= 1_000_000_000.0 {
        (1_000_000_000.0, "B")
    } else if magnitude >= 1_000_000.0 {
        (1_000_000.0, "M")
    } else {
        (1_000.0, "K")
    };
    format!("{}{suffix}", compact_scaled(value / divisor))
}

fn compact_scaled(value: f64) -> String {
    let scaled = (value * 10.0).round() / 10.0;
    let number = format!("{scaled:.1}");
    number.strip_suffix(".0").unwrap_or(&number).to_owned()
}

fn group_digits(integer: &str) -> String {
    let (sign, digits) = integer
        .strip_prefix('-')
        .map_or(("", integer), |digits| ("-", digits));
    let mut grouped = String::with_capacity(integer.len() + integer.len() / 3);
    grouped.push_str(sign);
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(character);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::{
        format_compact_dollars, format_compact_tokens, format_full_dollars, format_row_dollars,
        format_scaled_tokens,
    };

    #[test]
    fn compact_dollars_match_ring_center_rules() {
        assert_eq!(format_compact_dollars(25.9887563), "$26");
        assert_eq!(format_compact_dollars(1_000.0), "$1K");
        assert_eq!(format_compact_dollars(1_250.0), "$1.3K");
        assert_eq!(format_compact_dollars(13_400.0), "$13.4K");
        assert_eq!(format_compact_dollars(2_000_000.0), "$2M");
        assert_eq!(format_compact_dollars(3_500_000_000.0), "$3.5B");
    }

    #[test]
    fn full_dollars_keep_grouped_cents() {
        assert_eq!(format_full_dollars(63.99), "$63.99");
        assert_eq!(format_full_dollars(1_234.56), "$1,234.56");
    }

    #[test]
    fn row_dollars_keep_cents_below_compaction_threshold() {
        assert_eq!(format_row_dollars(4.0), "$4.00");
        assert_eq!(format_row_dollars(999.999), "$1000.00");
        assert_eq!(format_row_dollars(1_250.0), "$1.3K");
    }

    #[test]
    fn compact_tokens_use_expected_magnitude_suffixes() {
        assert_eq!(format_compact_tokens(16_900_000.0), "16.9M");
        assert_eq!(format_compact_tokens(1_700_000_000.0), "1.7B");
        assert_eq!(format_compact_tokens(1_500.0), "1.5K");
        assert_eq!(format_compact_tokens(420.0), "420");
        assert_eq!(
            format_scaled_tokens(16_900_000.0),
            ("16.9".to_owned(), "million")
        );
    }
}

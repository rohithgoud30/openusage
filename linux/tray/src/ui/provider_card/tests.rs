use super::{bounded_left_text, meter_fill_fraction, should_show_pace_note, unbounded_value_text};
use crate::model::{LimitResource, ResourceKind};
use crate::pace::MeterSeverity;
use crate::settings::UsageDisplay;

#[test]
fn bounded_metrics_are_formatted_as_amount_left() {
    let percent = resource(ResourceKind::Consumption, "percent");
    assert_eq!(
        bounded_left_text(&percent, UsageDisplay::Remaining).as_deref(),
        Some("36% left")
    );
    assert_eq!(
        bounded_left_text(&percent, UsageDisplay::Used).as_deref(),
        Some("64% used")
    );

    let mut money = resource(ResourceKind::Consumption, "usd");
    money.limit = Some(500.0);
    money.used = Some(120.0);
    money.remaining = None;
    assert_eq!(
        bounded_left_text(&money, UsageDisplay::Remaining).as_deref(),
        Some("$380 left")
    );

    let mut count = resource(ResourceKind::Consumption, "");
    count.limit = Some(100.0);
    count.used = Some(17.0);
    count.remaining = None;
    assert_eq!(
        bounded_left_text(&count, UsageDisplay::Remaining).as_deref(),
        Some("83 left")
    );
}

#[test]
fn usage_display_inverts_unbounded_text_and_meter_direction() {
    let mut consumption = resource(ResourceKind::Consumption, "credits");
    consumption.limit = None;
    consumption.remaining = None;
    consumption.used = Some(1_503.0);
    assert_eq!(
        unbounded_value_text(&consumption, UsageDisplay::Remaining).as_deref(),
        Some("1503 credits left")
    );
    assert_eq!(
        unbounded_value_text(&consumption, UsageDisplay::Used).as_deref(),
        Some("1503 credits used")
    );

    let mut balance = resource(ResourceKind::Balance, "usd");
    balance.limit = None;
    balance.remaining = None;
    balance.used = None;
    balance.available = Some(4.92);
    assert_eq!(
        unbounded_value_text(&balance, UsageDisplay::Remaining).as_deref(),
        Some("$4.92")
    );

    let bounded = resource(ResourceKind::Consumption, "percent");
    assert_eq!(
        meter_fill_fraction(&bounded, UsageDisplay::Remaining),
        Some(0.36)
    );
    assert_eq!(
        meter_fill_fraction(&bounded, UsageDisplay::Used),
        Some(0.64)
    );
}

#[test]
fn healthy_pacing_is_hidden_by_default_but_can_be_forced_visible() {
    assert!(!should_show_pace_note(Some(MeterSeverity::Normal), false));
    assert!(should_show_pace_note(Some(MeterSeverity::Warning), false));
    assert!(should_show_pace_note(Some(MeterSeverity::Critical), false));
    assert!(should_show_pace_note(Some(MeterSeverity::Normal), true));
}

fn resource(kind: ResourceKind, unit: &str) -> LimitResource {
    LimitResource {
        kind,
        unit: unit.to_owned(),
        used: Some(64.0),
        available: None,
        limit: Some(100.0),
        remaining: Some(36.0),
        utilization: Some(0.64),
        resets_at: None,
        window_seconds: None,
        expires_at: None,
        estimated: None,
    }
}

use gtk4::prelude::*;

use crate::model::LimitResource;
use crate::tray::{compact_number, format_value};

use super::meter::availability_color;
use super::total_spend::format_row_dollars;

pub(super) fn build_extra_usage_row(
    credit_value: Option<&LimitResource>,
    credits: Option<&LimitResource>,
) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.add_css_class("provider-unbounded-row");
    row.append(&left_label("Extra Usage"));

    let value = extra_usage_value(credit_value, credits);
    row.append(&right_label(&value));
    row
}

fn extra_usage_value(
    credit_value: Option<&LimitResource>,
    credits: Option<&LimitResource>,
) -> String {
    let money = credit_value
        .and_then(|resource| resource.available.or(resource.used))
        .filter(|value| value.is_finite())
        .map(format_row_dollars);
    let credit_text = credits.and_then(|resource| {
        resource
            .available
            .or(resource.used)
            .filter(|value| value.is_finite())
            .map(|value| format_value(value, &resource.unit))
    });
    match (money, credit_text) {
        (Some(money), Some(credits)) => format!("{money} · {credits}"),
        (Some(money), None) => money,
        (None, Some(credits)) => credits,
        (None, None) => "No data".to_owned(),
    }
}

pub(super) fn build_reset_availability(available: f64) -> gtk4::Box {
    let status = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    status.set_halign(gtk4::Align::End);
    let dot = gtk4::DrawingArea::new();
    dot.set_content_width(8);
    dot.set_content_height(8);
    dot.set_size_request(8, 8);
    let has_available = available.is_finite() && available > 0.0;
    dot.set_draw_func(move |widget, context, width, height| {
        let color = availability_color(widget, has_available);
        context.set_source_rgba(
            f64::from(color.red()),
            f64::from(color.green()),
            f64::from(color.blue()),
            f64::from(color.alpha()),
        );
        let radius = f64::from(width.min(height).max(0)) / 2.0;
        context.arc(
            f64::from(width) / 2.0,
            f64::from(height) / 2.0,
            radius,
            0.0,
            std::f64::consts::TAU,
        );
        if let Err(error) = context.fill() {
            eprintln!("Could not draw reset availability dot: {error}");
        }
    });
    status.append(&dot);
    let text = if available.is_finite() {
        format!("{} available", compact_number(available))
    } else {
        "No data".to_owned()
    };
    status.append(&right_label(&text));
    status
}

fn left_label(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.add_css_class("heading");
    label.set_hexpand(true);
    label.set_halign(gtk4::Align::Start);
    label.set_xalign(0.0);
    label
}

fn right_label(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.set_halign(gtk4::Align::End);
    label.set_xalign(1.0);
    label
}

#[cfg(test)]
mod tests {
    use super::extra_usage_value;
    use crate::model::{LimitResource, ResourceKind};

    #[test]
    fn merges_money_and_credits_without_inventing_a_missing_side() {
        let money = resource("usd", Some(4.92));
        let credits = resource("credits", Some(123.0));
        assert_eq!(
            extra_usage_value(Some(&money), Some(&credits)),
            "$4.92 · 123 credits"
        );
        assert_eq!(extra_usage_value(Some(&money), None), "$4.92");
        assert_eq!(extra_usage_value(None, Some(&credits)), "123 credits");
        assert_eq!(extra_usage_value(None, None), "No data");
    }

    fn resource(unit: &str, available: Option<f64>) -> LimitResource {
        LimitResource {
            kind: ResourceKind::Balance,
            unit: unit.to_owned(),
            used: None,
            available,
            limit: None,
            remaining: None,
            utilization: None,
            resets_at: None,
            window_seconds: None,
            expires_at: None,
            estimated: None,
        }
    }
}

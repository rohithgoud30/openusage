use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use gtk4::gdk;
use gtk4::prelude::*;

use crate::model::{LimitResource, ProviderLimits, ResourceKind};
use crate::pace::{expected_progress, pace_note, severity};
use crate::rfc3339::{format_relative, format_reset_in, parse_rfc3339_utc};
use crate::settings::TraySettings;
use crate::tray::{display_key, format_value};

use super::icons::provider_icon_texture;
use super::meter::build_meter;

pub type ExpansionState = Rc<RefCell<HashMap<String, bool>>>;

pub fn install_css(display: &gdk::Display) {
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(
        "
        .provider-metrics-card {
            border-radius: 12px;
        }
        .provider-metric-row {
            padding: 14px 16px 12px 16px;
        }
        .provider-unbounded-row {
            padding: 14px 16px;
        }
        .provider-chevron {
            min-height: 30px;
        }
        ",
    );
    gtk4::style_context_add_provider_for_display(
        display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

pub fn build_provider_group(
    provider_id: &str,
    provider: &ProviderLimits,
    settings: &TraySettings,
    expansion_state: &ExpansionState,
) -> gtk4::Box {
    let group = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    group.append(&build_header(provider_id, provider));

    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    card.add_css_class("card");
    card.add_css_class("provider-metrics-card");

    let (always_shown, on_demand): (Vec<_>, Vec<_>) = provider
        .resources
        .iter()
        .partition(|(resource_id, _)| settings.metric_visible(provider_id, resource_id));

    append_resource_rows(&card, &always_shown, false);
    if !on_demand.is_empty() {
        let expanded = expansion_state
            .borrow()
            .get(provider_id)
            .copied()
            .unwrap_or(false);
        let on_demand_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        append_resource_rows(&on_demand_box, &on_demand, !always_shown.is_empty());
        on_demand_box.set_visible(expanded);
        card.append(&on_demand_box);
        card.append(&build_chevron(
            provider_id,
            expanded,
            &on_demand_box,
            expansion_state,
        ));
    }

    group.append(&card);
    group
}

fn build_header(provider_id: &str, provider: &ProviderLimits) -> gtk4::Box {
    let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 7);
    header.set_margin_start(8);
    header.set_margin_end(8);

    let name = gtk4::Label::new(Some(&provider.display_name));
    name.add_css_class("heading");
    name.set_xalign(0.0);
    header.append(&name);

    if let Some(plan) = provider.plan.as_deref() {
        let plan = gtk4::Label::new(Some(plan));
        plan.add_css_class("dim-label");
        plan.set_xalign(0.0);
        header.append(&plan);
    }
    if provider.stale {
        let stale = gtk4::Label::new(Some("Stale"));
        stale.add_css_class("warning");
        stale.add_css_class("caption");
        header.append(&stale);
    }

    let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);

    if let Some(texture) = provider_icon_texture(provider_id) {
        let icon = gtk4::Picture::for_paintable(&texture);
        icon.set_alternative_text(Some(&format!("{} icon", provider.display_name)));
        icon.set_content_fit(gtk4::ContentFit::Contain);
        icon.set_size_request(24, 24);
        icon.set_can_shrink(true);
        header.append(&icon);
    }
    header
}

fn append_resource_rows(
    container: &gtk4::Box,
    resources: &[(&String, &LimitResource)],
    mut needs_separator: bool,
) {
    for (resource_id, resource) in resources {
        if needs_separator {
            container.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        }
        container.append(&build_resource_row(resource_id, resource));
        needs_separator = true;
    }
}

fn build_resource_row(resource_id: &str, resource: &LimitResource) -> gtk4::Box {
    match resource.kind {
        ResourceKind::Consumption if resource.limit.is_some() => {
            build_bounded_row(resource_id, resource)
        }
        ResourceKind::Consumption | ResourceKind::Balance => {
            build_unbounded_row(resource_id, resource)
        }
    }
}

fn build_bounded_row(resource_id: &str, resource: &LimitResource) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Vertical, 7);
    row.add_css_class("provider-metric-row");

    let now = now_epoch_seconds();
    let reset_epoch = resource
        .resets_at
        .as_deref()
        .and_then(parse_timestamp_or_log);
    let limit = resource.limit.unwrap_or_default();

    let label_line = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    label_line.append(&left_label(&display_key(resource_id), true));
    if let (Some(used), Some(reset_epoch), Some(window_seconds)) =
        (resource.used, reset_epoch, resource.window_seconds)
    {
        if let Some(note) = pace_note(used, limit, reset_epoch, window_seconds, now) {
            label_line.append(&right_label(&note, true));
        }
    }
    row.append(&label_line);

    let amount_left = remaining_amount(resource, limit);
    let fill_fraction = amount_left
        .filter(|_| limit > 0.0)
        .map(|amount| (amount / limit).clamp(0.0, 1.0));
    let meter_severity = severity(
        resource.used,
        resource.limit,
        reset_epoch,
        resource.window_seconds,
        now,
    );
    let marker_fraction = reset_epoch
        .zip(resource.window_seconds)
        .and_then(|(reset, window)| expected_progress(reset, window, now))
        .map(|expected| 1.0 - expected);
    row.append(&build_meter(fill_fraction, meter_severity, marker_fraction));

    let primary_line = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    if let Some(left_text) = bounded_left_text(resource) {
        primary_line.append(&left_label(&left_text, false));
    } else {
        let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        primary_line.append(&spacer);
    }
    if let Some(reset_epoch) = reset_epoch {
        primary_line.append(&right_label(&format_reset_in(reset_epoch, now), true));
    }
    row.append(&primary_line);
    row
}

fn build_unbounded_row(resource_id: &str, resource: &LimitResource) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Vertical, 3);
    row.add_css_class("provider-unbounded-row");

    let value_line = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    value_line.append(&left_label(&display_key(resource_id), true));
    let value = unbounded_value_text(resource);
    if let Some(value) = value.as_deref() {
        value_line.append(&right_label(value, false));
    }
    row.append(&value_line);

    if value.is_some() {
        if let Some(context) = unbounded_context(resource) {
            let context_label = right_label(&context, true);
            context_label.add_css_class("caption");
            row.append(&context_label);
        }
    }
    row
}

fn build_chevron(
    provider_id: &str,
    expanded: bool,
    on_demand_box: &gtk4::Box,
    expansion_state: &ExpansionState,
) -> gtk4::Button {
    let button = gtk4::Button::from_icon_name(if expanded {
        "pan-up-symbolic"
    } else {
        "pan-down-symbolic"
    });
    button.add_css_class("flat");
    button.add_css_class("provider-chevron");
    button.set_halign(gtk4::Align::Center);
    button.set_tooltip_text(Some(if expanded {
        "Hide On Demand metrics"
    } else {
        "Show On Demand metrics"
    }));

    let provider_id = provider_id.to_owned();
    let on_demand_box = on_demand_box.clone();
    let expansion_state = Rc::clone(expansion_state);
    button.connect_clicked(move |button| {
        let expanded = {
            let mut states = expansion_state.borrow_mut();
            let expanded = !states.get(&provider_id).copied().unwrap_or(false);
            states.insert(provider_id.clone(), expanded);
            expanded
        };
        on_demand_box.set_visible(expanded);
        button.set_icon_name(if expanded {
            "pan-up-symbolic"
        } else {
            "pan-down-symbolic"
        });
        button.set_tooltip_text(Some(if expanded {
            "Hide On Demand metrics"
        } else {
            "Show On Demand metrics"
        }));
    });
    button
}

fn left_label(text: &str, semibold: bool) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.set_hexpand(true);
    label.set_halign(gtk4::Align::Start);
    label.set_xalign(0.0);
    if semibold {
        label.add_css_class("heading");
    }
    label
}

fn right_label(text: &str, secondary: bool) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.set_halign(gtk4::Align::End);
    label.set_xalign(1.0);
    if secondary {
        label.add_css_class("dim-label");
    }
    label
}

fn remaining_amount(resource: &LimitResource, limit: f64) -> Option<f64> {
    resource
        .remaining
        .or_else(|| resource.used.map(|used| limit - used))
        .map(|remaining| remaining.max(0.0))
}

fn bounded_left_text(resource: &LimitResource) -> Option<String> {
    let limit = resource.limit?;
    let amount = remaining_amount(resource, limit)?;
    Some(format!(
        "{} left",
        format_value(amount, &resource.unit).trim_end()
    ))
}

fn unbounded_value_text(resource: &LimitResource) -> Option<String> {
    let value = resource.available.or(resource.used)?;
    let formatted = format_value(value, &resource.unit);
    match resource.kind {
        ResourceKind::Consumption => Some(format!("{} left", formatted.trim_end())),
        ResourceKind::Balance => Some(formatted),
    }
}

fn unbounded_context(resource: &LimitResource) -> Option<String> {
    let mut context = Vec::new();
    if resource.estimated == Some(true) {
        context.push("Estimated".to_owned());
    }
    if let Some(soonest) = resource.expires_at.as_ref().and_then(|values| {
        values
            .iter()
            .filter_map(|value| parse_timestamp_or_log(value))
            .min()
    }) {
        context.push(format_relative(soonest, now_epoch_seconds()));
    }
    (!context.is_empty()).then(|| context.join(" · "))
}

fn parse_timestamp_or_log(value: &str) -> Option<i64> {
    match parse_rfc3339_utc(value) {
        Ok(timestamp) => Some(timestamp),
        Err(error) => {
            eprintln!("Could not parse provider timestamp {value:?}: {error:#}");
            None
        }
    }
}

fn now_epoch_seconds() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_secs()).unwrap_or(i64::MAX),
        Err(_) => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{bounded_left_text, unbounded_value_text};
    use crate::model::{LimitResource, ResourceKind};

    #[test]
    fn bounded_metrics_are_formatted_as_amount_left() {
        let percent = resource(ResourceKind::Consumption, "percent");
        assert_eq!(bounded_left_text(&percent).as_deref(), Some("36% left"));

        let mut money = resource(ResourceKind::Consumption, "usd");
        money.limit = Some(500.0);
        money.used = Some(120.0);
        money.remaining = None;
        assert_eq!(bounded_left_text(&money).as_deref(), Some("$380 left"));

        let mut count = resource(ResourceKind::Consumption, "");
        count.limit = Some(100.0);
        count.used = Some(17.0);
        count.remaining = None;
        assert_eq!(bounded_left_text(&count).as_deref(), Some("83 left"));
    }

    #[test]
    fn unbounded_consumption_is_left_but_balance_is_not() {
        let mut consumption = resource(ResourceKind::Consumption, "credits");
        consumption.limit = None;
        consumption.remaining = None;
        consumption.used = Some(1_503.0);
        assert_eq!(
            unbounded_value_text(&consumption).as_deref(),
            Some("1503 credits left")
        );

        let mut balance = resource(ResourceKind::Balance, "usd");
        balance.limit = None;
        balance.remaining = None;
        balance.used = None;
        balance.available = Some(4.92);
        assert_eq!(unbounded_value_text(&balance).as_deref(), Some("$4.92"));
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
}

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use gtk4::gdk;
use gtk4::prelude::*;

use crate::model::{LimitResource, ProviderLimits, ResourceKind, SpendEnvelope};
use crate::pace::{expected_progress, pace_note, severity, MeterSeverity};
use crate::rfc3339::{format_relative, format_reset, parse_rfc3339_utc};
use crate::settings::{Density, TraySettings, UsageDisplay};
use crate::tray::{display_key, format_value};

use super::icons::provider_icon_texture;
use super::meter::build_meter;
use super::provider_links::build_provider_link_buttons;
use super::provider_metrics::{has_extra_usage, partition_provider_metrics, ProviderMetric};
use super::provider_special::{build_extra_usage_row, build_reset_availability};
use super::provider_spend::append_spend_rows;
use super::usage_trend::build_usage_trend_row;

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
    spend: Option<&SpendEnvelope>,
    settings: &TraySettings,
    expansion_state: &ExpansionState,
) -> gtk4::Box {
    let group = gtk4::Box::new(
        gtk4::Orientation::Vertical,
        match settings.density {
            Density::Compact => 2,
            Density::Comfortable => 4,
        },
    );
    group.add_css_class("provider-group");
    group.append(&build_header(provider_id, provider, settings.density));

    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    card.add_css_class("card");
    card.add_css_class("provider-metrics-card");

    let credit_value = provider.resources.get("creditValue");
    let credits = provider.resources.get("credits");
    let (always_shown, on_demand) = partition_provider_metrics(provider_id, provider, settings);

    append_resource_rows(&card, &always_shown, false, settings);
    let shows_trend = provider.trend.is_some();
    if let Some(trend) = provider.trend.as_deref() {
        if !always_shown.is_empty() {
            card.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        }
        card.append(&build_usage_trend_row(trend));
    }

    let merge_extra_usage = has_extra_usage(provider);
    let visible_credit_value =
        merge_extra_usage && settings.metric_visible(provider_id, "creditValue");
    let visible_credits = merge_extra_usage && settings.metric_visible(provider_id, "credits");
    let shows_extra_usage = visible_credit_value || visible_credits;
    if shows_extra_usage {
        if !always_shown.is_empty() || shows_trend {
            card.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        }
        card.append(&build_extra_usage_row(
            visible_credit_value.then_some(credit_value).flatten(),
            visible_credits.then_some(credits).flatten(),
        ));
    }
    if !on_demand.is_empty() {
        let expanded = expansion_state
            .borrow()
            .get(provider_id)
            .copied()
            .unwrap_or(false);
        let on_demand_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        append_resource_rows(
            &on_demand_box,
            &on_demand,
            !always_shown.is_empty() || shows_trend || shows_extra_usage,
            settings,
        );
        on_demand_box.set_visible(expanded);
        card.append(&on_demand_box);
        card.append(&build_chevron(
            provider_id,
            expanded,
            &on_demand_box,
            expansion_state,
        ));
    }
    if let Some(spend) = spend {
        append_spend_rows(
            &card,
            provider_id,
            spend,
            !always_shown.is_empty() || shows_trend || !on_demand.is_empty() || shows_extra_usage,
        );
    }
    if let Some(buttons) = build_provider_link_buttons(&provider.links) {
        if card.first_child().is_some() {
            card.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        }
        buttons.add_css_class("provider-unbounded-row");
        card.append(&buttons);
    }

    group.append(&card);
    group
}

fn build_header(provider_id: &str, provider: &ProviderLimits, density: Density) -> gtk4::Box {
    let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 7);
    header.add_css_class("provider-header");
    header.set_margin_start(8);
    header.set_margin_end(8);

    if let Some(texture) = provider_icon_texture(provider_id) {
        let icon = gtk4::Picture::for_paintable(&texture);
        icon.set_alternative_text(Some(&format!("{} icon", provider.display_name)));
        icon.set_content_fit(gtk4::ContentFit::Contain);
        let icon_size = match density {
            Density::Compact => 14,
            Density::Comfortable => 16,
        };
        icon.set_size_request(icon_size, icon_size);
        icon.set_can_shrink(true);
        header.append(&icon);
    }

    let name = gtk4::Label::new(Some(&provider.display_name));
    name.add_css_class("heading");
    name.set_xalign(0.0);
    header.append(&name);

    if let Some(plan) = provider.plan.as_deref() {
        let plan = gtk4::Label::new(Some(plan));
        plan.add_css_class("dim-label");
        plan.add_css_class("provider-plan");
        plan.set_xalign(0.0);
        header.append(&plan);
    }
    if provider.stale {
        let stale = gtk4::Label::new(Some("Stale"));
        stale.add_css_class("warning");
        stale.add_css_class("caption");
        header.append(&stale);
    }

    header
}

fn append_resource_rows(
    container: &gtk4::Box,
    resources: &[ProviderMetric<'_>],
    mut needs_separator: bool,
    settings: &TraySettings,
) {
    for metric in resources {
        if needs_separator {
            container.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        }
        match metric {
            ProviderMetric::Populated { key, resource } => {
                container.append(&build_resource_row(key, resource, settings));
            }
            ProviderMetric::Missing { title, .. } => {
                container.append(&build_no_data_row(title));
            }
        }
        needs_separator = true;
    }
}

fn build_no_data_row(title: &str) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.add_css_class("provider-unbounded-row");
    row.append(&left_label(title, true));
    row.append(&right_label("— No data", true));
    row
}

fn build_resource_row(
    resource_id: &str,
    resource: &LimitResource,
    settings: &TraySettings,
) -> gtk4::Box {
    match resource.kind {
        ResourceKind::Consumption if resource.limit.is_some() => {
            build_bounded_row(resource_id, resource, settings)
        }
        ResourceKind::Consumption | ResourceKind::Balance => {
            build_unbounded_row(resource_id, resource, settings)
        }
    }
}

fn build_bounded_row(
    resource_id: &str,
    resource: &LimitResource,
    settings: &TraySettings,
) -> gtk4::Box {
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
    let meter_severity = severity(
        resource.used,
        resource.limit,
        reset_epoch,
        resource.window_seconds,
        now,
    );
    if let (Some(used), Some(reset_epoch), Some(window_seconds)) =
        (resource.used, reset_epoch, resource.window_seconds)
    {
        if should_show_pace_note(meter_severity, settings.always_show_pacing) {
            if let Some(note) = pace_note(used, limit, reset_epoch, window_seconds, now) {
                label_line.append(&right_label(&note, true));
            }
        }
    }
    row.append(&label_line);

    let fill_fraction = meter_fill_fraction(resource, settings.usage_display);
    let marker_fraction = reset_epoch
        .zip(resource.window_seconds)
        .and_then(|(reset, window)| expected_progress(reset, window, now))
        .map(|expected| match settings.usage_display {
            UsageDisplay::Remaining => 1.0 - expected,
            UsageDisplay::Used => expected,
        });
    row.append(&build_meter(fill_fraction, meter_severity, marker_fraction));

    let primary_line = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    if let Some(left_text) = bounded_left_text(resource, settings.usage_display) {
        primary_line.append(&left_label(&left_text, false));
    } else {
        let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        primary_line.append(&spacer);
    }
    if let Some(reset_epoch) = reset_epoch {
        primary_line.append(&right_label(
            &format_reset(reset_epoch, now, settings.reset_times, settings.time_format),
            true,
        ));
    }
    row.append(&primary_line);
    row
}

fn build_unbounded_row(
    resource_id: &str,
    resource: &LimitResource,
    settings: &TraySettings,
) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Vertical, 3);
    row.add_css_class("provider-unbounded-row");

    let value_line = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    value_line.append(&left_label(&display_key(resource_id), true));
    let value = unbounded_value_text(resource, settings.usage_display);
    if resource.unit == "resets" {
        if let Some(available) = resource.available {
            value_line.append(&build_reset_availability(available));
        }
    } else if let Some(value) = value.as_deref() {
        value_line.append(&right_label(value, false));
    }
    row.append(&value_line);

    if value.is_some() {
        if let Some(context) = unbounded_context(resource, settings) {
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

fn bounded_left_text(resource: &LimitResource, usage_display: UsageDisplay) -> Option<String> {
    let limit = resource.limit?;
    let (amount, suffix) = match usage_display {
        UsageDisplay::Remaining => (remaining_amount(resource, limit)?, "left"),
        UsageDisplay::Used => (resource.used?, "used"),
    };
    Some(format!(
        "{} {suffix}",
        format_value(amount, &resource.unit).trim_end()
    ))
}

fn meter_fill_fraction(resource: &LimitResource, usage_display: UsageDisplay) -> Option<f64> {
    let limit = resource.limit.filter(|limit| *limit > 0.0)?;
    let amount = match usage_display {
        UsageDisplay::Remaining => remaining_amount(resource, limit)?,
        UsageDisplay::Used => resource.used?,
    };
    Some((amount / limit).clamp(0.0, 1.0))
}

fn should_show_pace_note(meter_severity: Option<MeterSeverity>, always_show_pacing: bool) -> bool {
    always_show_pacing
        || matches!(
            meter_severity,
            Some(MeterSeverity::Warning | MeterSeverity::Critical)
        )
}

fn unbounded_value_text(resource: &LimitResource, usage_display: UsageDisplay) -> Option<String> {
    match resource.kind {
        ResourceKind::Consumption => {
            let (value, suffix) = match usage_display {
                UsageDisplay::Remaining => (
                    resource
                        .available
                        .or(resource.remaining)
                        .or(resource.used)?,
                    "left",
                ),
                UsageDisplay::Used => (resource.used?, "used"),
            };
            Some(format!(
                "{} {suffix}",
                format_value(value, &resource.unit).trim_end()
            ))
        }
        ResourceKind::Balance => {
            let value = resource.available.or(resource.used)?;
            Some(format_value(value, &resource.unit))
        }
    }
}

fn unbounded_context(resource: &LimitResource, settings: &TraySettings) -> Option<String> {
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
        context.push(match settings.reset_times {
            crate::settings::ResetTimes::Countdown => format_relative(soonest, now_epoch_seconds()),
            crate::settings::ResetTimes::ExactTime => format_reset(
                soonest,
                now_epoch_seconds(),
                settings.reset_times,
                settings.time_format,
            ),
        });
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
mod tests;

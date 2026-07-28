use std::time::{SystemTime, UNIX_EPOCH};

use gtk4::prelude::*;
use libadwaita::prelude::*;

use crate::model::{LimitResource, ProviderLimits, ResourceKind};
use crate::rfc3339::{format_relative, parse_rfc3339_utc};
use crate::settings::TraySettings;
use crate::tray::{compact_number, display_key, format_value};

pub fn build_provider_group(
    provider_id: &str,
    provider: &ProviderLimits,
    settings: &TraySettings,
) -> libadwaita::PreferencesGroup {
    let mut builder = libadwaita::PreferencesGroup::builder().title(&provider.display_name);
    if let Some(plan) = provider.plan.as_deref() {
        builder = builder.description(plan);
    }
    let group = builder.build();
    if provider.stale {
        let stale = gtk4::Label::new(Some("Stale"));
        stale.add_css_class("warning");
        stale.add_css_class("caption");
        group.set_header_suffix(Some(&stale));
    }

    for (resource_id, resource) in &provider.resources {
        if settings.metric_visible(provider_id, resource_id) {
            group.add(&build_resource_row(resource_id, resource));
        }
    }
    group
}

fn build_resource_row(resource_id: &str, resource: &LimitResource) -> libadwaita::ActionRow {
    let row = libadwaita::ActionRow::builder()
        .title(display_key(resource_id))
        .build();
    match resource.kind {
        ResourceKind::Consumption => build_consumption(&row, resource),
        ResourceKind::Balance => build_balance(&row, resource),
    }
    row
}

fn build_consumption(row: &libadwaita::ActionRow, resource: &LimitResource) {
    let Some(used) = resource.used else {
        row.set_subtitle("No data");
        return;
    };

    if let Some(limit) = resource.limit {
        let fraction = resource
            .utilization
            .or_else(|| (limit > 0.0).then_some(used / limit));
        let mut label = format!(
            "{} / {}",
            format_value(used, &resource.unit),
            format_value(limit, &resource.unit)
        );
        if let Some(utilization) = fraction {
            label.push_str(&format!(
                " ({}%)",
                compact_number((utilization * 100.0).clamp(0.0, 100.0))
            ));
            let progress = gtk4::ProgressBar::new();
            progress.set_fraction(utilization.clamp(0.0, 1.0));
            progress.set_size_request(140, -1);
            progress.set_valign(gtk4::Align::Center);
            row.add_suffix(&progress);
        }
        append_context(
            &mut label,
            resource.resets_at.as_deref(),
            resource.estimated,
        );
        row.set_subtitle(&label);
    } else {
        let mut label = format_value(used, &resource.unit);
        append_context(
            &mut label,
            resource.resets_at.as_deref(),
            resource.estimated,
        );
        row.set_subtitle(&label);
    }
}

fn build_balance(row: &libadwaita::ActionRow, resource: &LimitResource) {
    let Some(available) = resource.available else {
        row.set_subtitle("No data");
        return;
    };
    let mut label = format_value(available, &resource.unit);
    if let Some(expires_at) = resource.expires_at.as_ref() {
        let soonest = expires_at
            .iter()
            .filter_map(|value| parse_rfc3339_utc(value).ok())
            .min();
        if let Some(soonest) = soonest {
            label.push_str(" · ");
            label.push_str(&format_relative(soonest, now_epoch_seconds()));
        }
    }
    row.set_subtitle(&label);
}

fn append_context(label: &mut String, reset: Option<&str>, estimated: Option<bool>) {
    if estimated == Some(true) {
        label.push_str(" · Estimated");
    }
    if let Some(reset) = reset {
        match parse_rfc3339_utc(reset) {
            Ok(target) => {
                label.push_str(" · ");
                label.push_str(&format_relative(target, now_epoch_seconds()));
            }
            Err(error) => eprintln!("Could not parse reset timestamp {reset:?}: {error:#}"),
        }
    }
}

fn now_epoch_seconds() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_secs()).unwrap_or(i64::MAX),
        Err(_) => 0,
    }
}

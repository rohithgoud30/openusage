use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use gtk4::prelude::*;
use libadwaita::prelude::*;

use crate::model::LimitsEnvelope;
use crate::settings::{MetricSettings, TraySettings};
use crate::tray::display_key;

pub fn build_customize_window(
    app: &libadwaita::Application,
    settings: Arc<Mutex<TraySettings>>,
    envelope: Option<&LimitsEnvelope>,
) -> libadwaita::PreferencesWindow {
    let window = libadwaita::PreferencesWindow::builder()
        .application(app)
        .title("Customize OpenUsage")
        .default_width(600)
        .default_height(720)
        .build();
    let page = libadwaita::PreferencesPage::new();
    window.add(&page);
    let snapshot = settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();

    let provider_ids = known_provider_ids(&snapshot, envelope);
    if provider_ids.is_empty() {
        let group = libadwaita::PreferencesGroup::new();
        group.add(
            &libadwaita::ActionRow::builder()
                .title("Refresh to discover customizable metrics")
                .build(),
        );
        page.add(&group);
        return window;
    }

    for provider_id in provider_ids {
        let display_name = envelope
            .and_then(|value| value.providers.get(&provider_id))
            .map(|provider| provider.display_name.clone())
            .unwrap_or_else(|| display_key(&provider_id));
        let group = libadwaita::PreferencesGroup::new();
        let provider = libadwaita::ExpanderRow::builder()
            .title(display_name)
            .subtitle("Visibility, tray pins, and explicit order")
            .build();
        let metrics = ordered_metrics(&provider_id, &snapshot, envelope);
        for (visible, heading) in [(true, "Always Visible"), (false, "On Demand")] {
            let section = libadwaita::ActionRow::builder().title(heading).build();
            section.add_css_class("heading");
            section.set_activatable(false);
            provider.add_row(&section);
            for metric_id in metrics.iter().filter(|metric_id| {
                snapshot
                    .providers
                    .get(&provider_id)
                    .and_then(|provider| provider.metrics.get(*metric_id))
                    .map(|metric| metric.visible)
                    .unwrap_or(true)
                    == visible
            }) {
                provider.add_row(&build_metric_row(
                    Arc::clone(&settings),
                    &provider_id,
                    metric_id,
                    snapshot
                        .providers
                        .get(&provider_id)
                        .and_then(|provider| provider.metrics.get(metric_id))
                        .cloned()
                        .unwrap_or_default(),
                ));
            }
        }
        group.add(&provider);
        page.add(&group);
    }
    window
}

fn build_metric_row(
    settings: Arc<Mutex<TraySettings>>,
    provider_id: &str,
    metric_id: &str,
    metric: MetricSettings,
) -> libadwaita::SwitchRow {
    let row = libadwaita::SwitchRow::builder()
        .title(display_key(metric_id))
        .subtitle(format!(
            "Order {}",
            metric
                .order
                .map_or_else(|| "automatic".to_owned(), |order| (order + 1).to_string())
        ))
        .active(metric.visible)
        .build();
    let settings_for_visibility = Arc::clone(&settings);
    let provider_for_visibility = provider_id.to_owned();
    let metric_for_visibility = metric_id.to_owned();
    row.connect_active_notify(move |row| {
        update_metric(
            &settings_for_visibility,
            &provider_for_visibility,
            &metric_for_visibility,
            |metric| metric.visible = row.is_active(),
        );
    });

    let pin = gtk4::ToggleButton::new();
    pin.set_icon_name(if metric.pinned {
        "starred-symbolic"
    } else {
        "non-starred-symbolic"
    });
    pin.set_tooltip_text(Some("Pin this metric in the tray"));
    pin.set_active(metric.pinned);
    let settings_for_pin = Arc::clone(&settings);
    let provider_for_pin = provider_id.to_owned();
    let metric_for_pin = metric_id.to_owned();
    pin.connect_toggled(move |button| {
        button.set_icon_name(if button.is_active() {
            "starred-symbolic"
        } else {
            "non-starred-symbolic"
        });
        update_metric(
            &settings_for_pin,
            &provider_for_pin,
            &metric_for_pin,
            |metric| metric.pinned = button.is_active(),
        );
    });
    row.add_suffix(&pin);

    for (icon, tooltip, direction) in [
        ("go-up-symbolic", "Move metric up", -1),
        ("go-down-symbolic", "Move metric down", 1),
    ] {
        let button = gtk4::Button::from_icon_name(icon);
        button.set_tooltip_text(Some(tooltip));
        let settings_for_move = Arc::clone(&settings);
        let provider_for_move = provider_id.to_owned();
        let metric_for_move = metric_id.to_owned();
        button.connect_clicked(move |_| {
            move_metric(
                &settings_for_move,
                &provider_for_move,
                &metric_for_move,
                direction,
            );
        });
        row.add_suffix(&button);
    }
    row
}

fn move_metric(
    settings: &Arc<Mutex<TraySettings>>,
    provider_id: &str,
    metric_id: &str,
    direction: i32,
) {
    let mut guard = settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(provider) = guard.providers.get_mut(provider_id) else {
        return;
    };
    let mut ids = provider.metrics.keys().cloned().collect::<Vec<_>>();
    ids.sort_by(|left, right| {
        provider.metrics[left]
            .order
            .unwrap_or(u32::MAX)
            .cmp(&provider.metrics[right].order.unwrap_or(u32::MAX))
            .then_with(|| left.cmp(right))
    });
    let Some(index) = ids.iter().position(|id| id == metric_id) else {
        return;
    };
    let target = if direction < 0 {
        index.checked_sub(1)
    } else {
        index.checked_add(1).filter(|target| *target < ids.len())
    };
    let Some(target) = target else {
        return;
    };
    ids.swap(index, target);
    for (order, id) in ids.into_iter().enumerate() {
        if let Some(metric) = provider.metrics.get_mut(&id) {
            metric.order = u32::try_from(order).ok();
        }
    }
    save_or_log(&guard);
}

fn update_metric<F>(
    settings: &Arc<Mutex<TraySettings>>,
    provider_id: &str,
    metric_id: &str,
    update: F,
) where
    F: FnOnce(&mut MetricSettings),
{
    let mut guard = settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let metric = guard
        .providers
        .entry(provider_id.to_owned())
        .or_default()
        .metrics
        .entry(metric_id.to_owned())
        .or_default();
    update(metric);
    save_or_log(&guard);
}

fn ordered_metrics(
    provider_id: &str,
    settings: &TraySettings,
    envelope: Option<&LimitsEnvelope>,
) -> Vec<String> {
    let mut metrics = settings
        .providers
        .get(provider_id)
        .map(|provider| provider.metrics.keys().cloned().collect::<BTreeSet<_>>())
        .unwrap_or_default();
    if let Some(provider) = envelope.and_then(|value| value.providers.get(provider_id)) {
        metrics.extend(provider.resources.keys().cloned());
    }
    let mut metrics = metrics.into_iter().collect::<Vec<_>>();
    metrics.sort_by(|left, right| {
        let order = |metric_id: &str| {
            settings
                .providers
                .get(provider_id)
                .and_then(|provider| provider.metrics.get(metric_id))
                .and_then(|metric| metric.order)
                .unwrap_or(u32::MAX)
        };
        order(left).cmp(&order(right)).then_with(|| left.cmp(right))
    });
    metrics
}

fn known_provider_ids(
    settings: &TraySettings,
    envelope: Option<&LimitsEnvelope>,
) -> BTreeSet<String> {
    let mut ids = settings.providers.keys().cloned().collect::<BTreeSet<_>>();
    if let Some(envelope) = envelope {
        ids.extend(envelope.providers.keys().cloned());
    }
    ids
}

fn save_or_log(settings: &TraySettings) {
    if let Err(error) = settings.save() {
        eprintln!("Could not save OpenUsage tray settings: {error:#}");
    }
}

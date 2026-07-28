use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use gtk4::prelude::*;
use libadwaita::prelude::*;

use crate::model::LimitsEnvelope;
use crate::portal::{GlobalShortcutStatus, HYPRLAND_BIND};
use crate::settings::{MetricSettings, ProviderSettings, TraySettings};
use crate::tray::display_key;

pub fn build_settings_window(
    app: &libadwaita::Application,
    settings: Arc<Mutex<TraySettings>>,
    envelope: Option<&LimitsEnvelope>,
    portal_status: GlobalShortcutStatus,
) -> libadwaita::PreferencesWindow {
    let window = libadwaita::PreferencesWindow::builder()
        .application(app)
        .title("OpenUsage Settings")
        .default_width(560)
        .default_height(680)
        .build();
    let page = libadwaita::PreferencesPage::new();
    window.add(&page);

    let refresh_group = libadwaita::PreferencesGroup::builder()
        .title("Refresh")
        .build();
    let refresh_row = libadwaita::SpinRow::with_range(1.0, 1_440.0, 1.0);
    refresh_row.set_title("Refresh Interval");
    refresh_row.set_subtitle("Minutes");
    let refresh_minutes = settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .refresh_interval_secs
        .max(60) as f64
        / 60.0;
    refresh_row.set_value(refresh_minutes);
    let settings_for_refresh = Arc::clone(&settings);
    refresh_row.connect_value_notify(move |row| {
        let mut guard = settings_for_refresh
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.refresh_interval_secs = (row.value().round() as u64).saturating_mul(60);
        save_or_log(&guard);
    });
    refresh_group.add(&refresh_row);
    page.add(&refresh_group);

    let shortcut_group = libadwaita::PreferencesGroup::builder()
        .title("Global Shortcut")
        .build();
    let shortcut_text = match portal_status {
        GlobalShortcutStatus::Unavailable => format!(
            "This desktop does not provide the GlobalShortcuts portal. Add this to your compositor configuration:\n{HYPRLAND_BIND}"
        ),
        GlobalShortcutStatus::SessionRequested => {
            "The GlobalShortcuts portal accepted a session request. OpenUsage does not show a key recorder until the full portal binding handshake is available.".to_owned()
        }
    };
    let shortcut_row = libadwaita::ActionRow::builder()
        .title("Toggle Dashboard")
        .subtitle(shortcut_text)
        .build();
    shortcut_group.add(&shortcut_row);
    page.add(&shortcut_group);

    let snapshot = settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let provider_ids = known_provider_ids(&snapshot, envelope);
    if provider_ids.is_empty() {
        let group = libadwaita::PreferencesGroup::builder()
            .title("Providers")
            .build();
        group.add(
            &libadwaita::ActionRow::builder()
                .title("Refresh to see providers here")
                .build(),
        );
        page.add(&group);
        return window;
    }

    let providers_group = libadwaita::PreferencesGroup::builder()
        .title("Providers")
        .build();
    page.add(&providers_group);
    for provider_id in provider_ids {
        let provider_settings = snapshot
            .providers
            .get(&provider_id)
            .cloned()
            .unwrap_or_default();
        let display_name = envelope
            .and_then(|value| value.providers.get(&provider_id))
            .map(|provider| provider.display_name.clone())
            .unwrap_or_else(|| display_key(&provider_id));
        let provider_row = libadwaita::SwitchRow::builder()
            .title(&display_name)
            .active(provider_settings.enabled)
            .build();
        let settings_for_provider = Arc::clone(&settings);
        let provider_id_for_toggle = provider_id.clone();
        provider_row.connect_active_notify(move |row| {
            let mut guard = settings_for_provider
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard
                .providers
                .entry(provider_id_for_toggle.clone())
                .or_default()
                .enabled = row.is_active();
            save_or_log(&guard);
        });
        providers_group.add(&provider_row);

        let metrics = known_metrics(&provider_id, &provider_settings, envelope);
        if metrics.is_empty() {
            continue;
        }
        let metrics_group = libadwaita::PreferencesGroup::builder()
            .title(format!("{display_name} Metrics"))
            .build();
        metrics_group.set_visible(provider_settings.enabled);
        let metrics_group_for_toggle = metrics_group.clone();
        provider_row.connect_active_notify(move |row| {
            metrics_group_for_toggle.set_visible(row.is_active());
        });
        for metric_id in metrics {
            let metric = provider_settings
                .metrics
                .get(&metric_id)
                .cloned()
                .unwrap_or_default();
            add_metric_rows(
                &metrics_group,
                Arc::clone(&settings),
                &provider_id,
                &metric_id,
                metric,
            );
        }
        page.add(&metrics_group);
    }
    window
}

fn add_metric_rows(
    group: &libadwaita::PreferencesGroup,
    settings: Arc<Mutex<TraySettings>>,
    provider_id: &str,
    metric_id: &str,
    metric: MetricSettings,
) {
    let visible_row = libadwaita::SwitchRow::builder()
        .title(display_key(metric_id))
        .subtitle("Off tucks this behind the card's On Demand chevron instead of hiding it")
        .active(metric.visible)
        .build();
    let settings_for_visible = Arc::clone(&settings);
    let provider_for_visible = provider_id.to_owned();
    let metric_for_visible = metric_id.to_owned();
    visible_row.connect_active_notify(move |row| {
        update_metric(
            &settings_for_visible,
            &provider_for_visible,
            &metric_for_visible,
            |metric| metric.visible = row.is_active(),
        );
    });
    group.add(&visible_row);

    let pin_row = libadwaita::SwitchRow::builder()
        .title(format!("Pin {}", display_key(metric_id)))
        .subtitle("Show this value in the tray title and tooltip")
        .active(metric.pinned)
        .build();
    let provider_for_pin = provider_id.to_owned();
    let metric_for_pin = metric_id.to_owned();
    pin_row.connect_active_notify(move |row| {
        update_metric(&settings, &provider_for_pin, &metric_for_pin, |metric| {
            metric.pinned = row.is_active()
        });
    });
    group.add(&pin_row);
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
    let provider = guard.providers.entry(provider_id.to_owned()).or_default();
    let metric = provider.metrics.entry(metric_id.to_owned()).or_default();
    update(metric);
    save_or_log(&guard);
}

fn known_provider_ids(
    settings: &TraySettings,
    envelope: Option<&LimitsEnvelope>,
) -> BTreeSet<String> {
    let mut ids = settings.providers.keys().cloned().collect::<BTreeSet<_>>();
    if let Some(envelope) = envelope {
        ids.extend(envelope.providers.keys().cloned());
        ids.extend(
            envelope
                .errors
                .iter()
                .map(|error| error.provider_id.clone()),
        );
    }
    ids
}

fn known_metrics(
    provider_id: &str,
    provider_settings: &ProviderSettings,
    envelope: Option<&LimitsEnvelope>,
) -> BTreeSet<String> {
    let mut metrics = provider_settings
        .metrics
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>();
    if let Some(provider) = envelope.and_then(|value| value.providers.get(provider_id)) {
        metrics.extend(provider.resources.keys().cloned());
    }
    metrics
}

fn save_or_log(settings: &TraySettings) {
    if let Err(error) = settings.save() {
        eprintln!("Could not save OpenUsage tray settings: {error:#}");
    }
}

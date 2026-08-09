use std::cell::Cell;
use std::collections::BTreeSet;
use std::fs;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gtk4::prelude::*;
use libadwaita::prelude::*;

use crate::autostart;
use crate::logging;
use crate::model::LimitsEnvelope;
use crate::portal::{GlobalShortcutStatus, HYPRLAND_BIND};
use crate::settings::{
    Density, IconStyle, LogLevel, ResetTimes, Theme, TimeFormat, TraySettings, UsageDisplay,
};
use crate::tray::display_key;
use crate::xdg;

use super::appearance;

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
        .default_height(720)
        .build();
    let page = libadwaita::PreferencesPage::new();
    window.add(&page);
    let snapshot = settings_snapshot(&settings);

    add_general_group(&page, Arc::clone(&settings), &snapshot, &window);
    add_notification_group(&page, Arc::clone(&settings), &snapshot);
    add_shortcut_group(&page, portal_status);
    add_provider_group(&page, Arc::clone(&settings), &snapshot, envelope);
    add_advanced_group(&page, settings, &snapshot, &window);
    window
}

fn add_general_group(
    page: &libadwaita::PreferencesPage,
    settings: Arc<Mutex<TraySettings>>,
    snapshot: &TraySettings,
    window: &libadwaita::PreferencesWindow,
) {
    let group = libadwaita::PreferencesGroup::builder()
        .title("General")
        .build();

    let (launch_active, launch_error) = match autostart::is_enabled() {
        Ok(active) => (active, None),
        Err(error) => {
            eprintln!("Could not read OpenUsage autostart state: {error:#}");
            (
                false,
                Some(format!("Could not read launch-at-login state: {error:#}")),
            )
        }
    };
    let launch = libadwaita::SwitchRow::builder()
        .title("Launch at Login")
        .subtitle(launch_error.unwrap_or_default())
        .active(launch_active)
        .build();
    let changing = Rc::new(Cell::new(false));
    let changing_for_signal = Rc::clone(&changing);
    launch.connect_active_notify(move |row| {
        if changing_for_signal.replace(true) {
            return;
        }
        match autostart::set_enabled(row.is_active()) {
            Ok(()) => row.set_subtitle(""),
            Err(error) => {
                let message = format!("Could not update launch-at-login: {error:#}");
                eprintln!("{message}");
                row.set_subtitle(&message);
                row.set_active(!row.is_active());
            }
        }
        changing_for_signal.set(false);
    });
    group.add(&launch);

    let refresh = libadwaita::SpinRow::with_range(1.0, 1_440.0, 1.0);
    refresh.set_title("Refresh Interval");
    refresh.set_subtitle("Minutes");
    refresh.set_value(snapshot.refresh_interval_secs.max(60) as f64 / 60.0);
    let settings_for_refresh = Arc::clone(&settings);
    refresh.connect_value_notify(move |row| {
        update_settings(&settings_for_refresh, |settings| {
            settings.refresh_interval_secs = (row.value().round() as u64).saturating_mul(60);
        });
    });
    group.add(&refresh);

    let theme = combo_row(
        "Theme",
        &["System", "Light", "Dark"],
        match snapshot.theme {
            Theme::System => 0,
            Theme::Light => 1,
            Theme::Dark => 2,
        },
    );
    let settings_for_theme = Arc::clone(&settings);
    let display = gtk4::prelude::WidgetExt::display(window);
    theme.connect_selected_notify(move |row| {
        update_settings(&settings_for_theme, |settings| {
            settings.theme = match row.selected() {
                1 => Theme::Light,
                2 => Theme::Dark,
                _ => Theme::System,
            };
            appearance::apply(settings, &display);
        });
    });
    group.add(&theme);

    let icon_style = combo_row(
        "Icon Style",
        &["Text", "Bars"],
        u32::from(snapshot.icon_style == IconStyle::Bars),
    );
    let settings_for_icon_style = Arc::clone(&settings);
    icon_style.connect_selected_notify(move |row| {
        update_settings(&settings_for_icon_style, |settings| {
            settings.icon_style = if row.selected() == 0 {
                IconStyle::Text
            } else {
                IconStyle::Bars
            };
        });
    });
    group.add(&icon_style);

    let density = combo_row(
        "Density",
        &["Compact", "Comfortable"],
        u32::from(snapshot.density == Density::Comfortable),
    );
    let settings_for_density = Arc::clone(&settings);
    let display = gtk4::prelude::WidgetExt::display(window);
    density.connect_selected_notify(move |row| {
        update_settings(&settings_for_density, |settings| {
            settings.density = if row.selected() == 0 {
                Density::Compact
            } else {
                Density::Comfortable
            };
            appearance::apply(settings, &display);
        });
    });
    group.add(&density);

    let usage = combo_row(
        "Usage Display",
        &["Remaining", "Used"],
        u32::from(snapshot.usage_display == UsageDisplay::Used),
    );
    let settings_for_usage = Arc::clone(&settings);
    usage.connect_selected_notify(move |row| {
        update_settings(&settings_for_usage, |settings| {
            settings.usage_display = if row.selected() == 0 {
                UsageDisplay::Remaining
            } else {
                UsageDisplay::Used
            };
        });
    });
    group.add(&usage);

    add_switch(
        &group,
        Arc::clone(&settings),
        "Always Show Pacing",
        "Show healthy pacing notes as well as off-pace warnings",
        snapshot.always_show_pacing,
        |settings, value| settings.always_show_pacing = value,
    );
    add_switch(
        &group,
        Arc::clone(&settings),
        "Show Total Spend",
        "Show the spend summary above provider cards",
        snapshot.show_total_spend,
        |settings, value| settings.show_total_spend = value,
    );

    let time = combo_row(
        "Time Format",
        &["12-hour", "24-hour", "System"],
        match snapshot.time_format {
            TimeFormat::TwelveHour => 0,
            TimeFormat::TwentyFourHour => 1,
            TimeFormat::System => 2,
        },
    );
    let settings_for_time = Arc::clone(&settings);
    time.connect_selected_notify(move |row| {
        update_settings(&settings_for_time, |settings| {
            settings.time_format = match row.selected() {
                0 => TimeFormat::TwelveHour,
                1 => TimeFormat::TwentyFourHour,
                _ => TimeFormat::System,
            };
        });
    });
    group.add(&time);

    let resets = combo_row(
        "Reset Times",
        &["Countdown", "Exact Time"],
        u32::from(snapshot.reset_times == ResetTimes::ExactTime),
    );
    let settings_for_resets = Arc::clone(&settings);
    resets.connect_selected_notify(move |row| {
        update_settings(&settings_for_resets, |settings| {
            settings.reset_times = if row.selected() == 0 {
                ResetTimes::Countdown
            } else {
                ResetTimes::ExactTime
            };
        });
    });
    group.add(&resets);
    page.add(&group);
}

fn add_notification_group(
    page: &libadwaita::PreferencesPage,
    settings: Arc<Mutex<TraySettings>>,
    snapshot: &TraySettings,
) {
    let group = libadwaita::PreferencesGroup::builder()
        .title("Notifications")
        .description("Quota alerts are delivered through the desktop notification service.")
        .build();
    add_switch(
        &group,
        Arc::clone(&settings),
        "Almost Out",
        "Notify when remaining quota crosses below 10%",
        snapshot.notify_almost_out,
        |settings, value| settings.notify_almost_out = value,
    );
    add_switch(
        &group,
        Arc::clone(&settings),
        "Cutting It Close",
        "Notify on a healthy-to-close pacing edge",
        snapshot.notify_cutting_it_close,
        |settings, value| settings.notify_cutting_it_close = value,
    );
    add_switch(
        &group,
        settings,
        "Will Run Out",
        "Notify when pacing worsens into the running-out bucket",
        snapshot.notify_will_run_out,
        |settings, value| settings.notify_will_run_out = value,
    );
    page.add(&group);
}

fn add_shortcut_group(page: &libadwaita::PreferencesPage, portal_status: GlobalShortcutStatus) {
    let group = libadwaita::PreferencesGroup::builder()
        .title("Global Shortcut")
        .build();
    let subtitle = match portal_status {
        GlobalShortcutStatus::Unavailable => format!(
            "This desktop does not provide the GlobalShortcuts portal. Add:\n{HYPRLAND_BIND}"
        ),
        GlobalShortcutStatus::SessionRequested => {
            "The portal accepted a shortcut-session request; compositor setup may still be needed."
                .to_owned()
        }
    };
    group.add(
        &libadwaita::ActionRow::builder()
            .title("Toggle Dashboard")
            .subtitle(subtitle)
            .build(),
    );
    page.add(&group);
}

fn add_provider_group(
    page: &libadwaita::PreferencesPage,
    settings: Arc<Mutex<TraySettings>>,
    snapshot: &TraySettings,
    envelope: Option<&LimitsEnvelope>,
) {
    let group = libadwaita::PreferencesGroup::builder()
        .title("Providers")
        .description("Metric visibility, order, and pins live in Customize.")
        .build();
    let provider_ids = known_provider_ids(snapshot, envelope);
    if provider_ids.is_empty() {
        group.add(
            &libadwaita::ActionRow::builder()
                .title("Refresh to see providers here")
                .build(),
        );
    }
    for provider_id in provider_ids {
        let provider = snapshot
            .providers
            .get(&provider_id)
            .cloned()
            .unwrap_or_default();
        let display_name = envelope
            .and_then(|value| value.providers.get(&provider_id))
            .map(|provider| provider.display_name.clone())
            .unwrap_or_else(|| display_key(&provider_id));
        let row = libadwaita::SwitchRow::builder()
            .title(display_name)
            .active(provider.enabled)
            .build();
        let settings_for_provider = Arc::clone(&settings);
        row.connect_active_notify(move |row| {
            update_settings(&settings_for_provider, |settings| {
                settings
                    .providers
                    .entry(provider_id.clone())
                    .or_default()
                    .enabled = row.is_active();
            });
        });
        group.add(&row);
    }
    page.add(&group);
}

fn add_advanced_group(
    page: &libadwaita::PreferencesPage,
    settings: Arc<Mutex<TraySettings>>,
    snapshot: &TraySettings,
    window: &libadwaita::PreferencesWindow,
) {
    let group = libadwaita::PreferencesGroup::builder()
        .title("Advanced")
        .build();
    let log_level = combo_row(
        "Log Level",
        &["Error", "Warn", "Info", "Debug"],
        match snapshot.log_level {
            LogLevel::Error => 0,
            LogLevel::Warn => 1,
            LogLevel::Info => 2,
            LogLevel::Debug => 3,
        },
    );
    let settings_for_log = settings;
    log_level.connect_selected_notify(move |row| {
        update_settings(&settings_for_log, |settings| {
            settings.log_level = match row.selected() {
                0 => LogLevel::Error,
                1 => LogLevel::Warn,
                3 => LogLevel::Debug,
                _ => LogLevel::Info,
            };
            logging::set_level(settings.log_level);
        });
    });
    group.add(&log_level);

    let log_path = xdg::state_home()
        .map(|path| path.join("openusage"))
        .map_err(|error| {
            eprintln!("Could not resolve OpenUsage log path: {error:#}");
            error
        })
        .ok();
    let copy = libadwaita::ActionRow::builder()
        .title("Copy Log Path")
        .subtitle("Copy the XDG state directory path")
        .build();
    let copy_button = gtk4::Button::from_icon_name("edit-copy-symbolic");
    copy_button.set_valign(gtk4::Align::Center);
    let copy_path = log_path.clone();
    let display = gtk4::prelude::WidgetExt::display(window);
    copy_button.connect_clicked(move |_| {
        if let Some(path) = copy_path.as_ref() {
            display.clipboard().set_text(&path.to_string_lossy());
        }
    });
    copy.add_suffix(&copy_button);
    group.add(&copy);

    let open = libadwaita::ActionRow::builder()
        .title("Open Log Folder")
        .subtitle("Open $XDG_STATE_HOME/openusage")
        .build();
    let open_button = gtk4::Button::from_icon_name("folder-open-symbolic");
    open_button.set_valign(gtk4::Align::Center);
    open_button.set_sensitive(log_path.is_some());
    open_button.connect_clicked(move |_| {
        let Some(path) = log_path.as_ref() else {
            return;
        };
        if let Err(error) = fs::create_dir_all(path) {
            eprintln!("Could not create log directory {}: {error}", path.display());
            return;
        }
        let uri = gio::File::for_path(path).uri();
        if let Err(error) =
            gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>)
        {
            eprintln!("Could not open log directory {}: {error}", path.display());
        }
    });
    open.add_suffix(&open_button);
    group.add(&open);
    page.add(&group);
}

fn combo_row(title: &str, choices: &[&str], selected: u32) -> libadwaita::ComboRow {
    let model = gtk4::StringList::new(choices);
    libadwaita::ComboRow::builder()
        .title(title)
        .model(&model)
        .selected(selected)
        .build()
}

fn add_switch<F>(
    group: &libadwaita::PreferencesGroup,
    settings: Arc<Mutex<TraySettings>>,
    title: &str,
    subtitle: &str,
    active: bool,
    update: F,
) where
    F: Fn(&mut TraySettings, bool) + 'static,
{
    let row = libadwaita::SwitchRow::builder()
        .title(title)
        .subtitle(subtitle)
        .active(active)
        .build();
    row.connect_active_notify(move |row| {
        update_settings(&settings, |settings| update(settings, row.is_active()));
    });
    group.add(&row);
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

fn settings_snapshot(settings: &Arc<Mutex<TraySettings>>) -> TraySettings {
    settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn update_settings<F>(settings: &Arc<Mutex<TraySettings>>, update: F)
where
    F: FnOnce(&mut TraySettings),
{
    let mut guard = settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    update(&mut guard);
    if let Err(error) = guard.save() {
        eprintln!("Could not save OpenUsage tray settings: {error:#}");
    }
}

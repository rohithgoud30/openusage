use std::sync::mpsc::Sender;

use ksni::menu::StandardItem;
use ksni::{Handle, MenuItem, ToolTip, Tray, TrayService};

use crate::model::{LimitResource, LimitsEnvelope, ResourceKind};
use crate::settings::TraySettings;

#[derive(Clone, Copy, Debug)]
pub enum TrayAction {
    OpenDashboard,
    Refresh,
    Settings,
    Quit,
}

pub struct OpenUsageTray {
    title: String,
    description: String,
    actions: Sender<TrayAction>,
}

impl OpenUsageTray {
    pub fn start(actions: Sender<TrayAction>) -> Handle<Self> {
        let service = TrayService::new(Self {
            title: "OpenUsage".to_owned(),
            description: "Usage data has not loaded yet".to_owned(),
            actions,
        });
        let handle = service.handle();
        service.spawn();
        handle
    }

    pub fn update_from(&mut self, envelope: &LimitsEnvelope, settings: &TraySettings) {
        let lines = pinned_lines(envelope, settings);
        if let Some(first) = lines.first() {
            self.title = format!("OpenUsage · {first}");
            self.description = lines.join("\n");
        } else {
            self.title = "OpenUsage".to_owned();
            self.description = "No metrics are pinned".to_owned();
        }
    }

    fn send(&self, action: TrayAction) {
        if self.actions.send(action).is_err() {
            eprintln!("OpenUsage tray action receiver is no longer available");
        }
    }
}

impl Tray for OpenUsageTray {
    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(TrayAction::OpenDashboard);
    }

    fn id(&self) -> String {
        "openusage-tray".to_owned()
    }

    fn title(&self) -> String {
        self.title.clone()
    }

    fn icon_name(&self) -> String {
        "openusage-tray".to_owned()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            icon_name: "openusage-tray".to_owned(),
            title: self.title.clone(),
            description: self.description.clone(),
            ..ToolTip::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: "Open Dashboard".to_owned(),
                activate: Box::new(|tray: &mut Self| {
                    tray.send(TrayAction::OpenDashboard);
                }),
                ..StandardItem::default()
            }
            .into(),
            StandardItem {
                label: "Refresh Now".to_owned(),
                activate: Box::new(|tray: &mut Self| {
                    tray.send(TrayAction::Refresh);
                }),
                ..StandardItem::default()
            }
            .into(),
            StandardItem {
                label: "Settings".to_owned(),
                activate: Box::new(|tray: &mut Self| {
                    tray.send(TrayAction::Settings);
                }),
                ..StandardItem::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".to_owned(),
                activate: Box::new(|tray: &mut Self| {
                    tray.send(TrayAction::Quit);
                }),
                ..StandardItem::default()
            }
            .into(),
        ]
    }

    fn watcher_online(&self) {
        eprintln!("OpenUsage tray registered with org.kde.StatusNotifierWatcher");
    }

    fn watcher_offine(&self) -> bool {
        eprintln!(
            "OpenUsage could not find org.kde.StatusNotifierWatcher; waybar, Plasma, or another AppIndicator host must provide one. The tray will retry when one appears."
        );
        true
    }
}

fn pinned_lines(envelope: &LimitsEnvelope, settings: &TraySettings) -> Vec<String> {
    let mut lines = Vec::new();
    for (provider_id, provider) in &envelope.providers {
        if !settings.provider_enabled(provider_id) {
            continue;
        }
        let Some(provider_settings) = settings.providers.get(provider_id) else {
            continue;
        };
        for (metric_id, metric_settings) in &provider_settings.metrics {
            if !metric_settings.pinned {
                continue;
            }
            let Some(resource) = provider.resources.get(metric_id) else {
                continue;
            };
            let Some(value) = tray_value(resource) else {
                continue;
            };
            lines.push(format!(
                "{} {}: {}",
                provider.display_name,
                display_key(metric_id),
                value
            ));
        }
    }
    lines
}

fn tray_value(resource: &LimitResource) -> Option<String> {
    match resource.kind {
        ResourceKind::Consumption => resource
            .used
            .map(|value| format_value(value, &resource.unit)),
        ResourceKind::Balance => resource
            .available
            .map(|value| format_value(value, &resource.unit)),
    }
}

pub(crate) fn format_value(value: f64, unit: &str) -> String {
    match unit {
        "percent" => format!("{}%", compact_number(value)),
        "usd" => format!("${}", compact_money(value)),
        _ => format!("{} {unit}", compact_number(value)),
    }
}

pub(crate) fn compact_number(value: f64) -> String {
    if value.fract().abs() < f64::EPSILON {
        format!("{value:.0}")
    } else {
        let formatted = format!("{value:.3}");
        formatted
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

fn compact_money(value: f64) -> String {
    let formatted = format!("{value:.2}");
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

pub(crate) fn display_key(key: &str) -> String {
    let mut output = String::new();
    for (index, character) in key.chars().enumerate() {
        if index > 0 && character.is_uppercase() {
            output.push(' ');
        }
        if index == 0 {
            output.extend(character.to_uppercase());
        } else {
            output.push(character);
        }
    }
    output
}

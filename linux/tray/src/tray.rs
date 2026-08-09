use std::sync::mpsc::Sender;

use ksni::menu::StandardItem;
use ksni::{Handle, MenuItem, ToolTip, Tray, TrayService};

use crate::model::{LimitResource, LimitsEnvelope, ResourceKind};
use crate::settings::{IconStyle, LogLevel, TraySettings};
use crate::ui::tray_icon::{self, PinnedMetric};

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
    icon_pixmaps: Vec<ksni::Icon>,
    actions: Sender<TrayAction>,
}

impl OpenUsageTray {
    pub fn start(actions: Sender<TrayAction>) -> Handle<Self> {
        let icon_pixmaps = tray_icon::render(&[], IconStyle::default());
        let service = TrayService::new(Self {
            title: "OpenUsage".to_owned(),
            description: "Usage data has not loaded yet".to_owned(),
            icon_pixmaps,
            actions,
        });
        let handle = service.handle();
        service.spawn();
        handle
    }

    pub fn update_from(&mut self, envelope: &LimitsEnvelope, settings: &TraySettings) {
        let pinned = pinned_values(envelope, settings);
        let lines = pinned_lines(&pinned);
        if let Some(first) = lines.first() {
            self.title = format!("OpenUsage · {first}");
            self.description = lines.join("\n");
        } else {
            self.title = "OpenUsage".to_owned();
            self.description = "No metrics are pinned".to_owned();
        }
        self.icon_pixmaps = tray_icon::render(&group_pinned_metrics(&pinned), settings.icon_style);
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

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon_pixmaps.clone()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            icon_pixmap: self.icon_pixmaps.clone(),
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
        if crate::logging::enabled(LogLevel::Info) {
            eprintln!("OpenUsage tray registered with org.kde.StatusNotifierWatcher");
        }
    }

    fn watcher_offine(&self) -> bool {
        eprintln!(
            "OpenUsage could not find org.kde.StatusNotifierWatcher; waybar, Plasma, or another AppIndicator host must provide one. The tray will retry when one appears."
        );
        true
    }
}

#[derive(Debug, PartialEq)]
struct PinnedValue {
    provider_id: String,
    provider_display_name: String,
    metric_display_name: String,
    value: String,
    fraction: Option<f64>,
}

fn pinned_values(envelope: &LimitsEnvelope, settings: &TraySettings) -> Vec<PinnedValue> {
    let mut values = Vec::new();
    for (provider_id, provider) in &envelope.providers {
        if !settings.provider_enabled(provider_id) {
            continue;
        }
        let Some(provider_settings) = settings.providers.get(provider_id) else {
            continue;
        };
        let mut metrics = provider_settings.metrics.iter().collect::<Vec<_>>();
        metrics.sort_by(|(left_id, left), (right_id, right)| {
            left.order
                .unwrap_or(u32::MAX)
                .cmp(&right.order.unwrap_or(u32::MAX))
                .then_with(|| left_id.cmp(right_id))
        });
        for (metric_id, metric_settings) in metrics {
            if !metric_settings.pinned {
                continue;
            }
            let Some(resource) = provider.resources.get(metric_id) else {
                continue;
            };
            let Some(value) = tray_value(resource) else {
                continue;
            };
            values.push(PinnedValue {
                provider_id: provider_id.clone(),
                provider_display_name: provider.display_name.clone(),
                metric_display_name: display_key(metric_id),
                value,
                fraction: tray_fraction(resource),
            });
        }
    }
    values
}

fn pinned_lines(pinned: &[PinnedValue]) -> Vec<String> {
    pinned
        .iter()
        .map(|metric| {
            format!(
                "{} {}: {}",
                metric.provider_display_name, metric.metric_display_name, metric.value
            )
        })
        .collect()
}

fn group_pinned_metrics(pinned: &[PinnedValue]) -> Vec<PinnedMetric> {
    let mut groups: Vec<PinnedMetric> = Vec::new();
    for metric in pinned {
        if let Some(group) = groups
            .last_mut()
            .filter(|group| group.provider_id == metric.provider_id)
        {
            group.values.push(metric.value.clone());
            group.fractions.push(metric.fraction);
        } else {
            groups.push(PinnedMetric {
                provider_id: metric.provider_id.clone(),
                provider_display_name: metric.provider_display_name.clone(),
                values: vec![metric.value.clone()],
                fractions: vec![metric.fraction],
            });
        }
    }
    groups
}

fn tray_fraction(resource: &LimitResource) -> Option<f64> {
    match resource.kind {
        ResourceKind::Consumption => {
            let used = resource.used?;
            let limit = resource.limit?;
            if limit <= 0.0 {
                return None;
            }
            Some((used / limit).clamp(0.0, 1.0))
        }
        ResourceKind::Balance => None,
    }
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
        "resets" => format!("{} available", compact_number(value)),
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

#[cfg(test)]
mod tests {
    use crate::model::{LimitResource, LimitsEnvelope, ResourceKind};
    use crate::settings::TraySettings;
    use crate::ui::tray_icon::PinnedMetric;

    use super::{group_pinned_metrics, pinned_values, tray_fraction};

    #[test]
    fn extracts_and_groups_only_enabled_pinned_metrics_with_values() {
        let envelope: LimitsEnvelope =
            serde_json::from_str(include_str!("../tests/fixtures/limits.json"))
                .unwrap_or_else(|error| panic!("fixture must parse: {error}"));
        let mut settings = TraySettings::default();
        settings.merge_envelope(&envelope);

        for (provider_id, metric_id) in [
            ("claude", "extraUsage"),
            ("claude", "session"),
            ("codex", "creditValue"),
            ("opencode", "session"),
        ] {
            let metric = settings
                .providers
                .get_mut(provider_id)
                .and_then(|provider| provider.metrics.get_mut(metric_id))
                .unwrap_or_else(|| panic!("{provider_id}.{metric_id} must exist"));
            metric.pinned = true;
        }
        if let Some(codex) = settings.providers.get_mut("codex") {
            codex.enabled = false;
        }

        assert_eq!(
            group_pinned_metrics(&pinned_values(&envelope, &settings)),
            vec![
                PinnedMetric {
                    provider_id: "claude".to_owned(),
                    provider_display_name: "Claude".to_owned(),
                    values: vec!["$12.5".to_owned(), "42%".to_owned()],
                    fractions: vec![Some(0.125), Some(0.42)],
                },
                PinnedMetric {
                    provider_id: "opencode".to_owned(),
                    provider_display_name: "OpenCode".to_owned(),
                    values: vec!["$4.2".to_owned()],
                    fractions: vec![Some(0.168)],
                },
            ]
        );
    }

    #[test]
    fn computes_only_bounded_consumption_fractions_and_clamps_them() {
        assert_eq!(
            tray_fraction(&resource(
                ResourceKind::Consumption,
                Some(25.0),
                Some(100.0)
            )),
            Some(0.25)
        );
        assert_eq!(
            tray_fraction(&resource(
                ResourceKind::Consumption,
                Some(125.0),
                Some(100.0)
            )),
            Some(1.0)
        );
        assert_eq!(
            tray_fraction(&resource(ResourceKind::Balance, Some(25.0), Some(100.0))),
            None
        );
        assert_eq!(
            tray_fraction(&resource(ResourceKind::Consumption, Some(25.0), None)),
            None
        );
    }

    fn resource(kind: ResourceKind, used: Option<f64>, limit: Option<f64>) -> LimitResource {
        LimitResource {
            kind,
            unit: "percent".to_owned(),
            used,
            available: None,
            limit,
            remaining: None,
            utilization: None,
            resets_at: None,
            window_seconds: None,
            expires_at: None,
            estimated: None,
        }
    }
}

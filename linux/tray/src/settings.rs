use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::model::LimitsEnvelope;
use crate::xdg;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum IconStyle {
    #[default]
    Text,
    Bars,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Density {
    Compact,
    #[default]
    Comfortable,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum UsageDisplay {
    #[default]
    Remaining,
    Used,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum TimeFormat {
    TwelveHour,
    TwentyFourHour,
    #[default]
    System,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum ResetTimes {
    #[default]
    Countdown,
    ExactTime,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "kebab-case")]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct TraySettings {
    pub refresh_interval_secs: u64,
    pub theme: Theme,
    pub icon_style: IconStyle,
    pub density: Density,
    pub usage_display: UsageDisplay,
    pub always_show_pacing: bool,
    pub show_total_spend: bool,
    pub time_format: TimeFormat,
    pub reset_times: ResetTimes,
    pub notify_almost_out: bool,
    pub notify_cutting_it_close: bool,
    pub notify_will_run_out: bool,
    pub log_level: LogLevel,
    pub providers: BTreeMap<String, ProviderSettings>,
}

impl Default for TraySettings {
    fn default() -> Self {
        Self {
            refresh_interval_secs: 300,
            theme: Theme::System,
            icon_style: IconStyle::Text,
            density: Density::Comfortable,
            usage_display: UsageDisplay::Remaining,
            always_show_pacing: false,
            show_total_spend: true,
            time_format: TimeFormat::System,
            reset_times: ResetTimes::Countdown,
            notify_almost_out: false,
            notify_cutting_it_close: false,
            notify_will_run_out: false,
            log_level: LogLevel::Info,
            providers: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct ProviderSettings {
    pub enabled: bool,
    pub metrics: BTreeMap<String, MetricSettings>,
}

impl Default for ProviderSettings {
    fn default() -> Self {
        Self::enabled_by_default()
    }
}

impl ProviderSettings {
    fn enabled_by_default() -> Self {
        Self {
            enabled: true,
            metrics: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct MetricSettings {
    pub visible: bool,
    pub pinned: bool,
    pub order: Option<u32>,
}

impl Default for MetricSettings {
    fn default() -> Self {
        Self {
            visible: true,
            pinned: false,
            order: None,
        }
    }
}

impl TraySettings {
    pub fn load() -> Result<Self> {
        Self::load_from(&settings_path()?)
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let contents = fs::read_to_string(path)
            .with_context(|| format!("could not read tray settings at {}", path.display()))?;
        toml::from_str(&contents)
            .with_context(|| format!("could not parse tray settings at {}", path.display()))
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&settings_path()?)
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        let parent = path
            .parent()
            .context("tray settings path has no parent directory")?;
        fs::create_dir_all(parent).with_context(|| {
            format!(
                "could not create tray settings directory {}",
                parent.display()
            )
        })?;
        let contents =
            toml::to_string_pretty(self).context("could not serialize tray settings as TOML")?;
        fs::write(path, contents)
            .with_context(|| format!("could not write tray settings at {}", path.display()))
    }

    pub fn merge_envelope(&mut self, envelope: &LimitsEnvelope) {
        for provider_id in envelope
            .providers
            .keys()
            .chain(envelope.errors.iter().map(|error| &error.provider_id))
        {
            self.providers
                .entry(provider_id.clone())
                .or_insert_with(ProviderSettings::enabled_by_default);
        }
        for (provider_id, provider) in &envelope.providers {
            let provider_settings = self
                .providers
                .entry(provider_id.clone())
                .or_insert_with(ProviderSettings::enabled_by_default);
            for metric_id in provider.resources.keys() {
                provider_settings
                    .metrics
                    .entry(metric_id.clone())
                    .or_default();
            }
            for known in &provider.known_resources {
                if matches!(known.key.as_str(), "creditValue" | "credits") {
                    continue;
                }
                provider_settings
                    .metrics
                    .entry(known.key.clone())
                    .or_default();
            }
        }
    }

    pub fn provider_enabled(&self, provider_id: &str) -> bool {
        self.providers
            .get(provider_id)
            .map(|settings| settings.enabled)
            .unwrap_or(true)
    }

    pub fn metric_visible(&self, provider_id: &str, metric_id: &str) -> bool {
        self.providers
            .get(provider_id)
            .and_then(|provider| provider.metrics.get(metric_id))
            .map(|metric| metric.visible)
            .unwrap_or(true)
    }
}

pub fn settings_path() -> Result<PathBuf> {
    Ok(xdg::config_home()?.join("openusage").join("tray.toml"))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{
        Density, IconStyle, LogLevel, ResetTimes, Theme, TimeFormat, TraySettings, UsageDisplay,
    };
    use crate::model::LimitsEnvelope;

    #[test]
    fn defaults_are_preserved_for_an_empty_document() {
        let settings: TraySettings = toml::from_str("").unwrap_or_default();
        assert_eq!(settings.refresh_interval_secs, 300);
        assert_eq!(settings.theme, Theme::System);
        assert_eq!(settings.icon_style, IconStyle::Text);
        assert_eq!(settings.density, Density::Comfortable);
        assert_eq!(settings.usage_display, UsageDisplay::Remaining);
        assert!(!settings.always_show_pacing);
        assert!(settings.show_total_spend);
        assert_eq!(settings.time_format, TimeFormat::System);
        assert_eq!(settings.reset_times, ResetTimes::Countdown);
        assert!(!settings.notify_almost_out);
        assert!(!settings.notify_cutting_it_close);
        assert!(!settings.notify_will_run_out);
        assert_eq!(settings.log_level, LogLevel::Info);
        assert!(settings.providers.is_empty());
    }

    #[test]
    fn nested_display_defaults_do_not_invent_disabled_values() {
        let settings: TraySettings =
            toml::from_str("[providers.codex]\n[providers.codex.metrics.session]")
                .unwrap_or_default();
        assert!(settings.providers["codex"].enabled);
        assert!(settings.providers["codex"].metrics["session"].visible);
        assert!(!settings.providers["codex"].metrics["session"].pinned);
        assert_eq!(settings.providers["codex"].metrics["session"].order, None);
    }

    #[test]
    fn legacy_file_without_new_keys_round_trips_with_defaults() {
        let directory =
            std::env::temp_dir().join(format!("openusage-tray-legacy-{}", std::process::id()));
        let path = directory.join("tray.toml");
        assert!(fs::create_dir_all(&directory).is_ok());
        assert!(fs::write(
            &path,
            "refresh_interval_secs = 600\n[providers.codex]\nenabled = false\n"
        )
        .is_ok());
        let loaded = TraySettings::load_from(&path);
        assert!(loaded.as_ref().is_ok_and(|settings| {
            settings.refresh_interval_secs == 600
                && settings.theme == Theme::System
                && settings.icon_style == IconStyle::Text
                && settings.density == Density::Comfortable
                && !settings.providers["codex"].enabled
        }));
        let save_result = loaded.as_ref().ok().map(|settings| settings.save_to(&path));
        let reloaded = TraySettings::load_from(&path);
        let cleanup_result = fs::remove_dir_all(directory);

        assert!(save_result.is_some_and(|result| result.is_ok()));
        assert_eq!(reloaded.ok(), loaded.ok());
        assert!(cleanup_result.is_ok());
    }

    #[test]
    fn partial_new_settings_preserve_every_other_default_and_nested_values() {
        let settings: TraySettings = toml::from_str(
            r#"
theme = "dark"
usage_display = "used"
notify_almost_out = true

[providers.codex]
enabled = false

[providers.codex.metrics.session]
pinned = true
order = 7
"#,
        )
        .unwrap_or_default();

        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.usage_display, UsageDisplay::Used);
        assert!(settings.notify_almost_out);
        assert_eq!(settings.density, Density::Comfortable);
        assert!(!settings.always_show_pacing);
        assert!(settings.show_total_spend);
        assert_eq!(settings.time_format, TimeFormat::System);
        assert_eq!(settings.reset_times, ResetTimes::Countdown);
        assert!(!settings.notify_cutting_it_close);
        assert!(!settings.notify_will_run_out);
        assert_eq!(settings.log_level, LogLevel::Info);
        assert!(!settings.providers["codex"].enabled);
        assert!(settings.providers["codex"].metrics["session"].visible);
        assert!(settings.providers["codex"].metrics["session"].pinned);
        assert_eq!(
            settings.providers["codex"].metrics["session"].order,
            Some(7)
        );

        let directory =
            std::env::temp_dir().join(format!("openusage-tray-partial-{}", std::process::id()));
        let path = directory.join("tray.toml");
        assert!(settings.save_to(&path).is_ok());
        assert_eq!(TraySettings::load_from(&path).ok(), Some(settings));
        assert!(fs::remove_dir_all(directory).is_ok());
    }

    #[test]
    fn saves_and_loads_every_new_setting() {
        let directory =
            std::env::temp_dir().join(format!("openusage-tray-settings-{}", std::process::id()));
        let path = directory.join("tray.toml");
        let settings = TraySettings {
            theme: Theme::Light,
            icon_style: IconStyle::Bars,
            density: Density::Compact,
            usage_display: UsageDisplay::Used,
            always_show_pacing: true,
            show_total_spend: false,
            time_format: TimeFormat::TwentyFourHour,
            reset_times: ResetTimes::ExactTime,
            notify_almost_out: true,
            notify_cutting_it_close: true,
            notify_will_run_out: true,
            log_level: LogLevel::Debug,
            ..TraySettings::default()
        };
        let save_result = settings.save_to(&path);
        let serialized = fs::read_to_string(&path);
        let loaded = TraySettings::load_from(&path);
        let cleanup_result = fs::remove_dir_all(directory);

        assert!(save_result.is_ok());
        assert!(serialized
            .as_ref()
            .is_ok_and(|contents| contents.contains("icon_style = \"bars\"")));
        assert_eq!(loaded.ok(), Some(settings));
        assert!(cleanup_result.is_ok());
    }

    #[test]
    fn icon_style_uses_kebab_case_toml_values() {
        let text: TraySettings = toml::from_str("icon_style = \"text\"").unwrap_or_default();
        let bars: TraySettings = toml::from_str("icon_style = \"bars\"").unwrap_or_default();

        assert_eq!(text.icon_style, IconStyle::Text);
        assert_eq!(bars.icon_style, IconStyle::Bars);
        assert!(
            toml::to_string(&text).is_ok_and(|contents| contents.contains("icon_style = \"text\""))
        );
        assert!(
            toml::to_string(&bars).is_ok_and(|contents| contents.contains("icon_style = \"bars\""))
        );
    }

    #[test]
    fn merge_envelope_seeds_known_missing_metrics_except_merged_credit_keys() {
        let envelope: LimitsEnvelope = serde_json::from_str(
            r#"{
                "schema": "openusage.limits.v1",
                "generatedAt": "2026-07-28T12:00:00Z",
                "providers": {
                    "codex": {
                        "displayName": "Codex",
                        "plan": null,
                        "fetchedAt": "2026-07-28T12:00:00Z",
                        "expiresAt": "2026-07-28T12:05:00Z",
                        "stale": false,
                        "knownResources": [
                            {"key": "session", "title": "Session", "kind": "consumption"},
                            {"key": "weekly", "title": "Weekly", "kind": "consumption"},
                            {"key": "credits", "title": "Extra Usage", "kind": "balance"},
                            {"key": "creditValue", "title": "Extra Usage", "kind": "balance"}
                        ],
                        "resources": {
                            "weekly": {
                                "kind": "consumption",
                                "unit": "percent",
                                "used": 5,
                                "limit": 100
                            }
                        },
                        "links": []
                    }
                },
                "errors": []
            }"#,
        )
        .unwrap_or_else(|error| panic!("settings merge envelope must parse: {error}"));
        let mut settings = TraySettings::default();

        settings.merge_envelope(&envelope);

        let metrics = &settings.providers["codex"].metrics;
        assert!(metrics.contains_key("session"));
        assert!(metrics.contains_key("weekly"));
        assert!(!metrics.contains_key("credits"));
        assert!(!metrics.contains_key("creditValue"));
    }
}

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::model::LimitsEnvelope;
use crate::xdg;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct TraySettings {
    pub refresh_interval_secs: u64,
    pub providers: BTreeMap<String, ProviderSettings>,
}

impl Default for TraySettings {
    fn default() -> Self {
        Self {
            refresh_interval_secs: 300,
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
}

impl Default for MetricSettings {
    fn default() -> Self {
        Self {
            visible: true,
            pinned: false,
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

    use super::TraySettings;

    #[test]
    fn defaults_are_preserved_for_an_empty_document() {
        let settings: TraySettings = toml::from_str("").unwrap_or_default();
        assert_eq!(settings.refresh_interval_secs, 300);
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
    }

    #[test]
    fn saves_and_loads_toml() {
        let directory =
            std::env::temp_dir().join(format!("openusage-tray-settings-{}", std::process::id()));
        let path = directory.join("tray.toml");
        let settings = TraySettings::default();
        let save_result = settings.save_to(&path);
        let loaded = TraySettings::load_from(&path);
        let cleanup_result = fs::remove_dir_all(directory);

        assert!(save_result.is_ok());
        assert_eq!(loaded.ok(), Some(settings));
        assert!(cleanup_result.is_ok());
    }
}

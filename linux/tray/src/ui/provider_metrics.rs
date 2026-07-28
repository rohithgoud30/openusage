use std::collections::HashMap;

use crate::model::{LimitResource, ProviderLimits};
use crate::settings::TraySettings;

const EXTRA_USAGE_KEYS: [&str; 2] = ["creditValue", "credits"];

#[derive(Clone, Copy, Debug)]
pub(super) enum ProviderMetric<'a> {
    Populated {
        key: &'a str,
        resource: &'a LimitResource,
    },
    Missing {
        key: &'a str,
        title: &'a str,
    },
}

impl ProviderMetric<'_> {
    pub(super) fn key(&self) -> &str {
        match self {
            Self::Populated { key, .. } | Self::Missing { key, .. } => key,
        }
    }
}

pub(super) fn partition_provider_metrics<'a>(
    provider_id: &str,
    provider: &'a ProviderLimits,
    settings: &TraySettings,
) -> (Vec<ProviderMetric<'a>>, Vec<ProviderMetric<'a>>) {
    let merge_extra_usage = has_extra_usage(provider);
    let mut metrics = provider
        .resources
        .iter()
        .filter(|(key, _)| !merge_extra_usage || !EXTRA_USAGE_KEYS.contains(&key.as_str()))
        .map(|(key, resource)| ProviderMetric::Populated { key, resource })
        .collect::<Vec<_>>();

    metrics.extend(
        provider
            .known_resources
            .iter()
            .filter(|known| {
                !provider.resources.contains_key(&known.key)
                    && !EXTRA_USAGE_KEYS.contains(&known.key.as_str())
            })
            .map(|known| ProviderMetric::Missing {
                key: &known.key,
                title: &known.title,
            }),
    );

    let known_positions = provider
        .known_resources
        .iter()
        .enumerate()
        .map(|(position, resource)| (resource.key.as_str(), position))
        .collect::<HashMap<_, _>>();
    metrics.sort_by(|left, right| {
        metric_order(settings, provider_id, left.key())
            .cmp(&metric_order(settings, provider_id, right.key()))
            .then_with(|| {
                known_positions
                    .get(left.key())
                    .unwrap_or(&usize::MAX)
                    .cmp(known_positions.get(right.key()).unwrap_or(&usize::MAX))
            })
            .then_with(|| left.key().cmp(right.key()))
    });

    metrics
        .into_iter()
        .partition(|metric| settings.metric_visible(provider_id, metric.key()))
}

pub(super) fn has_extra_usage(provider: &ProviderLimits) -> bool {
    EXTRA_USAGE_KEYS
        .iter()
        .all(|key| provider.resources.contains_key(*key))
        || provider
            .known_resources
            .iter()
            .any(|known| EXTRA_USAGE_KEYS.contains(&known.key.as_str()))
}

fn metric_order(settings: &TraySettings, provider_id: &str, metric_id: &str) -> u32 {
    settings
        .providers
        .get(provider_id)
        .and_then(|provider| provider.metrics.get(metric_id))
        .and_then(|metric| metric.order)
        .unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{has_extra_usage, partition_provider_metrics, ProviderMetric};
    use crate::model::{KnownResource, LimitResource, ProviderLimits, ResourceKind};
    use crate::settings::{MetricSettings, ProviderSettings, TraySettings};

    #[test]
    fn adds_only_known_but_absent_metrics() {
        let provider = provider(
            &["weekly"],
            &[
                known("session", "Session"),
                known("weekly", "Weekly"),
                known("spark", "Spark"),
            ],
        );

        let (always, on_demand) =
            partition_provider_metrics("codex", &provider, &TraySettings::default());

        assert_eq!(keys(&always), ["session", "weekly", "spark"]);
        assert_eq!(missing_keys(&always), ["session", "spark"]);
        assert!(on_demand.is_empty());
    }

    #[test]
    fn declared_order_interleaves_missing_and_populated_metrics() {
        let provider = provider(
            &["alpha", "charlie"],
            &[
                known("alpha", "Alpha"),
                known("bravo", "Bravo"),
                known("charlie", "Charlie"),
            ],
        );

        let (always, _) = partition_provider_metrics("codex", &provider, &TraySettings::default());

        assert_eq!(keys(&always), ["alpha", "bravo", "charlie"]);
    }

    #[test]
    fn credit_pair_never_creates_generic_missing_rows() {
        let provider = provider(
            &[],
            &[
                known("credits", "Extra Usage"),
                known("creditValue", "Extra Usage"),
                known("session", "Session"),
            ],
        );

        let (always, _) = partition_provider_metrics("codex", &provider, &TraySettings::default());

        assert!(has_extra_usage(&provider));
        assert_eq!(keys(&always), ["session"]);
        assert_eq!(missing_keys(&always), ["session"]);
    }

    #[test]
    fn hidden_missing_metric_moves_to_on_demand() {
        let provider = provider(&[], &[known("session", "Session")]);
        let mut settings = TraySettings::default();
        let mut provider_settings = ProviderSettings::default();
        provider_settings.metrics.insert(
            "session".to_owned(),
            MetricSettings {
                visible: false,
                ..MetricSettings::default()
            },
        );
        settings
            .providers
            .insert("codex".to_owned(), provider_settings);

        let (always, on_demand) = partition_provider_metrics("codex", &provider, &settings);

        assert!(always.is_empty());
        assert_eq!(missing_keys(&on_demand), ["session"]);
    }

    #[test]
    fn absent_known_resources_preserve_alphabetical_resource_order() {
        let provider = provider(&["zeta", "alpha", "middle"], &[]);

        let (always, _) = partition_provider_metrics("codex", &provider, &TraySettings::default());

        assert_eq!(keys(&always), ["alpha", "middle", "zeta"]);
        assert!(missing_keys(&always).is_empty());
    }

    fn keys<'a>(metrics: &'a [ProviderMetric<'a>]) -> Vec<&'a str> {
        metrics.iter().map(ProviderMetric::key).collect()
    }

    fn missing_keys<'a>(metrics: &'a [ProviderMetric<'a>]) -> Vec<&'a str> {
        metrics
            .iter()
            .filter_map(|metric| match metric {
                ProviderMetric::Missing { key, .. } => Some(*key),
                ProviderMetric::Populated { .. } => None,
            })
            .collect()
    }

    fn provider(resource_keys: &[&str], known_resources: &[KnownResource]) -> ProviderLimits {
        ProviderLimits {
            display_name: "Codex".to_owned(),
            plan: None,
            fetched_at: "2026-07-28T12:00:00Z".to_owned(),
            expires_at: "2026-07-28T12:05:00Z".to_owned(),
            stale: false,
            known_resources: known_resources.to_vec(),
            resources: resource_keys
                .iter()
                .map(|key| ((*key).to_owned(), resource()))
                .collect::<BTreeMap<_, _>>(),
            links: Vec::new(),
            trend: None,
        }
    }

    fn known(key: &str, title: &str) -> KnownResource {
        KnownResource {
            key: key.to_owned(),
            title: title.to_owned(),
            kind: ResourceKind::Consumption,
        }
    }

    fn resource() -> LimitResource {
        LimitResource {
            kind: ResourceKind::Consumption,
            unit: "percent".to_owned(),
            used: Some(1.0),
            available: None,
            limit: Some(100.0),
            remaining: Some(99.0),
            utilization: Some(0.01),
            resets_at: None,
            window_seconds: None,
            expires_at: None,
            estimated: None,
        }
    }
}

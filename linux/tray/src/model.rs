use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LimitsEnvelope {
    pub schema: String,
    pub generated_at: String,
    pub providers: BTreeMap<String, ProviderLimits>,
    #[serde(default)]
    pub spend: Option<SpendEnvelope>,
    pub errors: Vec<ProviderError>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpendEnvelope {
    #[serde(default)]
    pub today: Option<SpendPeriod>,
    #[serde(default)]
    pub yesterday: Option<SpendPeriod>,
    #[serde(default)]
    pub last30_days: Option<SpendPeriod>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpendPeriod {
    #[serde(rename = "totalUSD")]
    pub total_usd: f64,
    #[serde(default)]
    pub providers: Vec<SpendProviderAmount>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpendProviderAmount {
    pub provider_id: String,
    pub display_name: String,
    #[serde(rename = "amountUSD")]
    pub amount_usd: f64,
    pub tokens: f64,
    pub estimated: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderLimits {
    pub display_name: String,
    pub plan: Option<String>,
    pub fetched_at: String,
    pub expires_at: String,
    pub stale: bool,
    #[serde(default)]
    pub known_resources: Vec<KnownResource>,
    pub resources: BTreeMap<String, LimitResource>,
    #[serde(default)]
    pub links: Vec<ProviderLink>,
    #[serde(default)]
    pub trend: Option<Vec<TrendPoint>>,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KnownResource {
    pub key: String,
    pub title: String,
    pub kind: ResourceKind,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderLink {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    pub date: String,
    pub value: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LimitResource {
    pub kind: ResourceKind,
    pub unit: String,
    pub used: Option<f64>,
    pub available: Option<f64>,
    pub limit: Option<f64>,
    pub remaining: Option<f64>,
    pub utilization: Option<f64>,
    pub resets_at: Option<String>,
    pub window_seconds: Option<f64>,
    pub expires_at: Option<Vec<String>>,
    pub estimated: Option<bool>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ResourceKind {
    Consumption,
    Balance,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderError {
    pub provider_id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    pub message: String,
    #[serde(default)]
    pub links: Vec<ProviderLink>,
}

#[cfg(test)]
mod tests {
    use super::{LimitsEnvelope, ResourceKind};

    fn parse_envelope(spend: &str) -> LimitsEnvelope {
        let json = format!(
            r#"{{
                "schema": "openusage.limits.v1",
                "generatedAt": "2026-07-28T12:00:00Z",
                "providers": {{}},
                {spend}
                "errors": []
            }}"#
        );
        serde_json::from_str(&json).unwrap_or_else(|error| panic!("envelope must parse: {error}"))
    }

    #[test]
    fn deserializes_all_spend_periods_from_camel_case_wire_shape() {
        let envelope = parse_envelope(
            r#""spend": {
                "today": {
                    "totalUSD": 25.9887563,
                    "providers": [
                        {
                            "providerId": "claude",
                            "displayName": "Claude",
                            "amountUSD": 13.2221643,
                            "tokens": 26123333,
                            "estimated": true
                        }
                    ]
                },
                "yesterday": {
                    "totalUSD": 106.22,
                    "providers": []
                },
                "last30Days": {
                    "totalUSD": 162.8004285,
                    "providers": [
                        {
                            "providerId": "codex",
                            "displayName": "Codex",
                            "amountUSD": 12.766592,
                            "tokens": 16358614,
                            "estimated": true
                        }
                    ]
                }
            },"#,
        );

        let spend = envelope.spend.unwrap_or_else(|| panic!("spend is present"));
        assert_eq!(
            spend.today.as_ref().map(|period| period.total_usd),
            Some(25.9887563)
        );
        assert_eq!(
            spend.yesterday.as_ref().map(|period| period.total_usd),
            Some(106.22)
        );
        assert_eq!(
            spend.last30_days.as_ref().map(|period| period.total_usd),
            Some(162.8004285)
        );
        let provider = spend
            .today
            .as_ref()
            .and_then(|period| period.providers.first())
            .unwrap_or_else(|| panic!("today provider is present"));
        assert_eq!(provider.provider_id, "claude");
        assert_eq!(provider.display_name, "Claude");
        assert_eq!(provider.amount_usd, 13.2221643);
        assert_eq!(provider.tokens, 26_123_333.0);
        assert!(provider.estimated);
    }

    #[test]
    fn deserializes_envelope_without_spend() {
        let envelope = parse_envelope("");
        assert!(envelope.spend.is_none());
    }

    #[test]
    fn deserializes_spend_with_absent_periods() {
        let envelope = parse_envelope(
            r#""spend": {
                "yesterday": {
                    "totalUSD": 12.5,
                    "providers": []
                }
            },"#,
        );

        let spend = envelope.spend.unwrap_or_else(|| panic!("spend is present"));
        assert!(spend.today.is_none());
        assert!(spend.last30_days.is_none());
        assert_eq!(
            spend.yesterday.as_ref().map(|period| period.total_usd),
            Some(12.5)
        );
    }

    #[test]
    fn deserializes_period_with_absent_providers_as_empty() {
        let envelope = parse_envelope(
            r#""spend": {
                "today": {
                    "totalUSD": 4.25
                }
            },"#,
        );

        assert_eq!(
            envelope
                .spend
                .as_ref()
                .and_then(|spend| spend.today.as_ref())
                .map(|period| period.providers.len()),
            Some(0)
        );
    }

    #[test]
    fn deserializes_provider_metadata_and_error_links() {
        let json = r#"{
            "schema": "openusage.limits.v1",
            "generatedAt": "2026-07-28T12:00:00Z",
            "providers": {
                "codex": {
                    "displayName": "Codex",
                    "plan": "Pro",
                    "fetchedAt": "2026-07-28T12:00:00Z",
                    "expiresAt": "2026-07-28T12:05:00Z",
                    "stale": false,
                    "knownResources": [
                        {"key": "session", "title": "Session", "kind": "consumption"}
                    ],
                    "resources": {},
                    "links": [
                        {"label": "Dashboard", "url": "https://example.com/usage"}
                    ],
                    "trend": [
                        {"date": "2026-07-28", "value": 42}
                    ]
                }
            },
            "errors": [
                {
                    "providerId": "opencode",
                    "displayName": "OpenCode",
                    "message": "Not configured",
                    "links": [
                        {"label": "Activity", "url": "https://example.com/activity"}
                    ]
                }
            ]
        }"#;

        let envelope: LimitsEnvelope = serde_json::from_str(json)
            .unwrap_or_else(|error| panic!("provider metadata envelope must parse: {error}"));
        let provider = envelope
            .providers
            .get("codex")
            .unwrap_or_else(|| panic!("codex provider is present"));
        assert_eq!(provider.known_resources[0].key, "session");
        assert_eq!(provider.known_resources[0].title, "Session");
        assert_eq!(provider.known_resources[0].kind, ResourceKind::Consumption);
        assert_eq!(provider.links[0].label, "Dashboard");
        assert_eq!(provider.links[0].url, "https://example.com/usage");
        let trend = provider
            .trend
            .as_ref()
            .unwrap_or_else(|| panic!("trend is present"));
        assert_eq!(trend[0].date, "2026-07-28");
        assert_eq!(trend[0].value, 42.0);
        assert_eq!(envelope.errors[0].links[0].label, "Activity");
    }

    #[test]
    fn absent_provider_metadata_and_error_links_use_back_compatible_defaults() {
        let json = r#"{
            "schema": "openusage.limits.v1",
            "generatedAt": "2026-07-28T12:00:00Z",
            "providers": {
                "codex": {
                    "displayName": "Codex",
                    "plan": null,
                    "fetchedAt": "2026-07-28T12:00:00Z",
                    "expiresAt": "2026-07-28T12:05:00Z",
                    "stale": false,
                    "resources": {}
                }
            },
            "errors": [
                {"providerId": "opencode", "message": "Not configured"}
            ]
        }"#;

        let envelope: LimitsEnvelope = serde_json::from_str(json)
            .unwrap_or_else(|error| panic!("legacy envelope must parse: {error}"));
        let provider = envelope
            .providers
            .get("codex")
            .unwrap_or_else(|| panic!("codex provider is present"));
        assert!(provider.known_resources.is_empty());
        assert!(provider.links.is_empty());
        assert!(provider.trend.is_none());
        assert!(envelope.errors[0].links.is_empty());
    }
}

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
    pub resources: BTreeMap<String, LimitResource>,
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
}

#[cfg(test)]
mod tests {
    use super::LimitsEnvelope;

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
}

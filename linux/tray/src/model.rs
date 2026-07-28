use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LimitsEnvelope {
    pub schema: String,
    pub generated_at: String,
    pub providers: BTreeMap<String, ProviderLimits>,
    pub errors: Vec<ProviderError>,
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

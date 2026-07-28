use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};

use super::LimitsSource;
use crate::model::LimitsEnvelope;

pub struct FixtureLimitsSource {
    path: PathBuf,
}

impl FixtureLimitsSource {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl LimitsSource for FixtureLimitsSource {
    fn fetch(&self, _force: bool) -> Result<LimitsEnvelope> {
        let contents = fs::read(&self.path)
            .with_context(|| format!("could not read fixture {}", self.path.display()))?;
        let envelope: LimitsEnvelope = serde_json::from_slice(&contents)
            .with_context(|| format!("fixture {} is not valid limits JSON", self.path.display()))?;
        if envelope.schema != "openusage.limits.v1" {
            anyhow::bail!(
                "fixture {} uses unsupported schema {:?}",
                self.path.display(),
                envelope.schema
            );
        }
        Ok(envelope)
    }
}

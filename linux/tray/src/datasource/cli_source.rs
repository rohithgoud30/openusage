use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{bail, Context, Result};

use super::LimitsSource;
use crate::logging;
use crate::model::LimitsEnvelope;
use crate::settings::LogLevel;

pub struct CliLimitsSource;

impl CliLimitsSource {
    pub fn new() -> Self {
        Self
    }

    fn development_binary() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.build/release/openusage")
    }

    fn run(&self, force: bool) -> Result<Output> {
        let development_binary = Self::development_binary();
        let binary = if is_executable(&development_binary) {
            development_binary
        } else {
            PathBuf::from("openusage")
        };

        let mut command = Command::new(&binary);
        if force {
            command.arg("--force");
        }
        command.output().map_err(|error| {
            if binary == Path::new("openusage") && error.kind() == io::ErrorKind::NotFound {
                anyhow::anyhow!(
                    "the openusage CLI was not found; build it at .build/release/openusage or install it on PATH"
                )
            } else {
                anyhow::anyhow!("could not run {}: {error}", binary.display())
            }
        })
    }
}

impl Default for CliLimitsSource {
    fn default() -> Self {
        Self::new()
    }
}

impl LimitsSource for CliLimitsSource {
    fn fetch(&self, force: bool) -> Result<LimitsEnvelope> {
        let output = self.run(force)?;
        if output.stdout.is_empty() {
            if output.status.success() {
                bail!("the openusage CLI returned no JSON output");
            }
            bail!(
                "the openusage CLI exited with {} and returned no usable JSON{}",
                exit_description(&output),
                stderr_suffix(&output)
            );
        }

        let parsed = serde_json::from_slice::<LimitsEnvelope>(&output.stdout);
        let envelope = match parsed {
            Ok(envelope) => envelope,
            Err(error) if output.status.success() => {
                return Err(error).context("the openusage CLI returned malformed limits JSON");
            }
            Err(error) => {
                bail!(
                    "the openusage CLI exited with {} and returned malformed limits JSON: {error}{}",
                    exit_description(&output),
                    stderr_suffix(&output)
                );
            }
        };

        if envelope.schema != "openusage.limits.v1" {
            bail!(
                "the openusage CLI returned unsupported schema {:?}; expected openusage.limits.v1",
                envelope.schema
            );
        }
        if !output.status.success() && logging::enabled(LogLevel::Warn) {
            eprintln!(
                "openusage CLI exited with {}, but its limits envelope was usable",
                exit_description(&output)
            );
        }
        Ok(envelope)
    }
}

fn stderr_suffix(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let trimmed = stderr.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        format!(": {trimmed}")
    }
}

fn exit_description(output: &Output) -> String {
    output
        .status
        .code()
        .map(|code| format!("status {code}"))
        .unwrap_or_else(|| "a signal".to_owned())
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    fs::metadata(path)
        .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

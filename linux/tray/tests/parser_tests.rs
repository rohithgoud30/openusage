use std::fs;
use std::path::Path;

use openusage_tray::datasource::{FixtureLimitsSource, LimitsSource};
use openusage_tray::model::{LimitsEnvelope, ResourceKind};

fn fixture() -> LimitsEnvelope {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/limits.json");
    let bytes = fs::read(path).unwrap_or_default();
    serde_json::from_slice(&bytes).unwrap_or_else(|error| panic!("fixture must parse: {error}"))
}

#[test]
fn deserializes_every_provider_and_optional_shape() {
    let envelope = fixture();
    assert_eq!(envelope.schema, "openusage.limits.v1");
    assert_eq!(envelope.providers.len(), 4);
    assert_eq!(envelope.errors.len(), 2);
    assert_eq!(
        envelope.errors[0].display_name.as_deref(),
        Some("Antigravity")
    );
    assert!(envelope.errors[1].display_name.is_none());

    let claude = &envelope.providers["claude"];
    assert_eq!(claude.plan.as_deref(), Some("Team 5x"));
    assert!(!claude.stale);
    let session = &claude.resources["session"];
    assert_eq!(session.kind, ResourceKind::Consumption);
    assert_eq!(session.used, Some(42.0));
    assert_eq!(session.available, None);
    assert_eq!(session.limit, Some(100.0));
    assert_eq!(session.remaining, Some(58.0));
    assert_eq!(session.utilization, Some(0.42));
    assert_eq!(session.window_seconds, Some(18_000.0));
    assert_eq!(session.estimated, None);

    let sonnet = &claude.resources["sonnet"];
    assert_eq!(sonnet.resets_at, None);
    assert_eq!(sonnet.window_seconds, None);
    let fable = &claude.resources["fable"];
    assert_eq!(fable.resets_at, None);
    assert_eq!(fable.window_seconds, None);

    let codex = &envelope.providers["codex"];
    assert!(codex.stale);
    let resets = &codex.resources["rateLimitResets"];
    assert_eq!(resets.kind, ResourceKind::Balance);
    assert_eq!(resets.available, Some(2.0));
    assert_eq!(resets.used, None);
    assert_eq!(resets.expires_at.as_ref().map(Vec::len), Some(2));

    let grok = &envelope.providers["grok"];
    assert_eq!(grok.resources.len(), 1);
    assert_eq!(grok.resources["weekly"].unit, "percent");

    let opencode = &envelope.providers["opencode"];
    assert_eq!(opencode.plan, None);
    assert_eq!(opencode.resources["session"].estimated, Some(true));
    assert_eq!(opencode.resources["weekly"].estimated, Some(true));
    assert_eq!(opencode.resources["monthly"].estimated, Some(true));
}

#[test]
fn preserves_error_messages_verbatim() {
    let envelope = fixture();
    assert_eq!(envelope.errors[0].provider_id, "antigravity");
    assert!(envelope.errors[0].message.contains("macOS Keychain"));
    assert_eq!(envelope.errors[1].provider_id, "cursor");
}

#[test]
fn fixture_source_reads_the_file_on_demand() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/limits.json");
    let source = FixtureLimitsSource::new(path);
    let envelope = source.fetch(true);
    assert_eq!(
        envelope
            .as_ref()
            .ok()
            .map(|value| value.generated_at.as_str()),
        Some("2026-07-27T20:05:00.000Z")
    );
}

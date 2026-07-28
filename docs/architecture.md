# Architecture

OpenUsage is a Linux-only project with two cooperating parts:

- A SwiftPM library target and one-shot `openusage` executable under `Sources/`.
- A Rust GTK4/libadwaita shell under `linux/tray` that invokes the CLI and consumes
  `openusage.limits.v1` JSON.

There is no Xcode project or Swift desktop executable. See [OpenUsage on Linux](linux-port.md) for
platform setup and limitations.

## Swift core

`Sources/OpenUsage` is grouped by role:

- `Models/` — normalized values such as `MetricLine`, `ProviderSnapshot`, and resource descriptors.
- `Providers/` — working modules for Claude, Codex, Grok, and OpenCode, plus shared provider helpers.
- `Stores/` — snapshot caching, provider enablement, layout persistence, and shared refresh state.
- `Services/` — HTTP, usage reading, account assembly, and the limits/legacy response serializers.
- `Pricing/` — layered model catalogs, aliases, cache handling, and token-cost estimation.
- `Platform/` — XDG paths, Secret Service credentials, autostart, and Linux logging adapters.
- `Support/` — formatting, parsing, redaction, and other small shared helpers.

`Sources/OpenUsageCLI` contains argument parsing and the executable entry point.

## Composition

`UsageReader` is the one-shot composition boundary. It warms shell discovery, asks
`ProviderAccountAssembly` for account-specific Claude cards, creates the canonical runtimes through
`ProviderCatalog`, builds the `WidgetRegistry`, applies provider enablement, reads or refreshes
`ProviderSnapshotCache`, and serializes the result through `LocalLimitsAPI`.

The Rust shell stays independent of provider internals: its data source runs the CLI and decodes the
stable JSON envelope. It owns the persistent refresh timer, GTK windows, tray icon, and
`$XDG_CONFIG_HOME/openusage/tray.toml`.

## Provider pipeline

Each supported provider conforms to `ProviderRuntime`. A refresh flows through:

1. An auth store that reads an existing local login or local provider data.
2. A usage client or local scanner that obtains the source values.
3. A mapper that returns a normalized `ProviderSnapshot` of `MetricLine` values.

Claude, Codex, and Grok combine live limits with local JSONL spend scans. OpenCode reads local SQLite
records and their recorded per-message costs. JSONL parse records are cached under
`$XDG_DATA_HOME/openusage/log-scan-cache/`.

Unsupported provider runtimes are explicit stubs in
`Sources/OpenUsage/Platform/UnsupportedProviders.swift`. They remain in the catalog and return an
error naming the unavailable Linux credential source.

## Stores and persistence

- `WidgetDataStore` coordinates provider refreshes and latest snapshots.
- `ProviderSnapshotCache` persists successful normalized snapshots.
- `ProviderEnablementStore` persists which core providers are enabled.
- `LayoutStore` and `LayoutPersistence` retain provider ordering and legacy normalized-layout state
  used at the serialization boundary.

The GTK tray has its own display settings; see [Settings](settings.md). Core data, config, cache, and
logs follow the XDG locations listed in [the Linux guide](linux-port.md#application-directories).

## Limits contract

`LocalLimitsAPI` projects descriptor-backed scalar resources into the
`openusage.limits.v1` envelope. The CLI prints that envelope directly, and the tray uses it without
re-parsing display strings. See [Limits JSON and local HTTP contract](local-http-api.md).

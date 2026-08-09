# Provider Enablement

The Swift core and Rust tray keep separate provider choices.

## Core selection

`ProviderEnablementStore` controls which provider IDs a collection read includes. A provider requested
explicitly with `openusage <id>` is read even when disabled. Older disabled-list settings migrate to
the current enabled-list representation without changing the user's choices.

The core still contains `FirstRunSeeder` and `NewProviderSeeder` for clients that run the shared
first-run lifecycle. Their credential probes call each runtime's `hasLocalCredentials()` concurrently
and never use the network. If detection finds nothing, the retained seeder's current fallback is
Claude, Codex, and Cursor; Cursor then remains an explicit unsupported-on-Linux entry. The shipped
Linux CLI is one-shot and does not invoke that lifecycle. With no persisted enabled list, its
legacy-compatible default is all catalog entries enabled, so unsupported entries return visible errors
rather than disappearing.

## Tray selection

The GTK tray discovers providers and errors from the CLI envelope. New provider IDs default to enabled.
Each provider has an independent switch under [Settings](settings.md#providers-and-metrics); turning it
off hides both its data card and its error card. The choice is stored in
`$XDG_CONFIG_HOME/openusage/tray.toml`.

Metric visibility, explicit order, and tray pins live in the dashboard's
[Customize window](dashboard.md#customize-window), not the Settings provider group. They are still
stored in `tray.toml` and do not modify the Swift core's provider enablement or normalized snapshots.

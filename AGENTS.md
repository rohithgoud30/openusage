# AGENTS.md

OpenUsage is a Linux-only personal fork: a Swift core and `openusage` CLI under
`Sources/OpenUsage`, plus a Rust GTK4/libadwaita tray shell under `linux/tray`. The tray consumes the
CLI's stable `openusage.limits.v1` JSON. See [the schema](docs/local-http-api.md) and
[the Linux port overview](docs/linux-port.md).

This file documents the engineering conventions for the project. Read it before contributing.

## Agent Instructions

AGENTS.md is the source of truth for agent instructions in this repository. CLAUDE.md files may only point to the nearest AGENTS.md file with `@AGENTS.md`; do not add guidance, duplicate instructions, or project rules to CLAUDE.md.

## Architecture

- SwiftPM builds the platform-neutral core and one-shot `openusage` CLI; the Rust shell presents that
  data through GTK4/libadwaita and a StatusNotifierItem tray icon.
- Swift 6 with strict concurrency.
- Providers implement the small `ProviderRuntime` protocol: an auth store reads credentials already on
  the user's machine, a usage client calls the provider's API, and a mapper normalizes the response into
  `MetricLine` values.
- See [architecture.md](docs/architecture.md) and [linux-port.md](docs/linux-port.md).

## Providers

The supported providers are Claude Code, Codex, Grok, and OpenCode. Unsupported providers remain
visible and return an explicit unsupported-on-Linux error naming the unavailable credential source;
they are never silently dropped. See
`Sources/OpenUsage/Platform/UnsupportedProviders.swift`.

Conventions for modules under `Sources/OpenUsage/Providers/<Name>/`:

- **Structure:** one folder per supported provider with an auth store, usage client, and mapper
  conforming to `ProviderRuntime` — `refresh()` plus `hasLocalCredentials()`, the local-only credential
  probe used by first-run and new-provider detection. Mirror the same local credential sources and
  usability filters that `refresh()` starts with, reusing auth-store loaders instead of adding a second
  credential-reading path. See [adding-a-provider.md](docs/adding-a-provider.md) and
  [provider-enablement.md](docs/provider-enablement.md).
- **Model pricing:** Claude, Codex, and Grok spend imputation uses the shared engine in
  `Sources/OpenUsage/Pricing/`; OpenCode reads recorded costs from its local logs. The bundled
  LiteLLM/models.dev snapshots and the supplement provide offline pricing, aliases, overrides, and
  fast-variant multipliers. The supplement still contains Cursor-native historical entries, but Cursor
  is not a supported provider on Linux. See [pricing.md](docs/pricing.md).
- **Tray order:** the dashboard orders Claude, Codex, Grok, and OpenCode first, then any other IDs
  alphabetically. Keep `provider_rank` in `linux/tray/src/ui/dashboard.rs` aligned when adding a
  supported provider.

## Building and Testing

```sh
swift build
swift test

cd linux/tray
cargo build
cargo test
```

On Arch Linux, use `~/.local/bin/swift-linux` in place of `swift`; see
[linux-port.md](docs/linux-port.md) for the unsupported-toolchain setup and wrapper.

There is no hot reload. For the CLI, rebuild and run `.build/debug/openusage`. For the persistent tray,
rebuild under `linux/tray`, stop the running process, and launch
`./target/debug/openusage-tray` again.

## Pull Requests

Every PR description must follow this structure so reviewers can skim it quickly:

- **TL;DR** — open with a one- or two-sentence plain-English summary of the change.
- **What was happening** — plain-English bullet points describing the prior behavior, bug, or gap that motivated the change.
- **What this changes** — bullet points describing what the PR actually changes.
- **Heads-up** (optional) — noteworthy things a reviewer or future maintainer should consider (risks, follow-ups, trade-offs).
- **Tests** (optional) — how the change was verified.
- **Screenshots** (optional in general, but **required for any PR that makes a visual change**) — images of the affected UI after the change.

## Documentation

- Logic changes must update any docs in `docs/` that describe the affected behavior.
- Keep docs simple, less-technical, and easy to skim; exclude visual design details.

## Code Conventions

- Add a regression test when fixing a bug, where it fits.
- Keep files under ~500 LOC; split or refactor as needed.
- No new dependencies without justification.
- When adding a provider, follow the conventions in "## Providers".

## Error Handling

Always fail loudly into error logging and show friendly errors to the user. Do not add silent fallbacks
that hide real problems. Only validate at system boundaries (user input, external APIs); trust internal
code and framework guarantees.

# OpenUsage Documentation

These pages describe the Linux CLI, GTK tray shell, and shared Swift behavior.

## The application

- [OpenUsage on Linux](linux-port.md) — prerequisites, builds, XDG paths, packaging, and limitations
- [Dashboard](dashboard.md) — spend, provider cards, Customize, About, errors, and tray access
- [Settings](settings.md) — appearance, refresh, notifications, shortcut status, providers, and logs
- [Refreshing & caching](refreshing.md) — when data updates and what happens when a fetch fails
- [Model pricing](pricing.md) — how local token usage becomes estimated spend
- [Privacy & usage data](privacy.md) — local credentials, caches, and public pricing downloads

## Integrations

- [Command-line interface](cli.md) — one-shot cached and forced usage reads
- [Limits JSON and local HTTP contract](local-http-api.md) — stable machine-readable usage shapes
- [Proxy status](proxy.md) — current Linux limitation and planned environment-variable support

## Providers

- [Claude Code](providers/claude.md)
- [Codex](providers/codex.md)
- [Grok](providers/grok.md)
- [OpenCode](providers/opencode.md)

## For developers

- [Architecture](architecture.md) — Swift core, CLI composition, provider pipeline, stores, and Rust shell
- [Adding a provider](adding-a-provider.md) — the metric contract and register/test/document steps
- [Provider enablement](provider-enablement.md) — persisted core and tray provider choices
- [Debugging & capturing logs](debugging.md) — local build/run commands and Linux logs
- [Logging](logging.md) — file location, levels, tags, redaction, and rotation

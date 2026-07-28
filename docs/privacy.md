# Privacy and Local Data

This Linux fork has no product analytics or crash-report upload. It does not provide a privacy toggle
because there is no telemetry feature to control.

## Credentials

OpenUsage reads provider-owned local files and, for Claude Code and Codex fallbacks, the freedesktop
Secret Service keyring through `secret-tool`. A Secret Service provider may be gnome-keyring, KWallet,
or another compatible implementation.

Credentials are used only for the corresponding provider request. They are never included in CLI
JSON, tray output, or logs. See each [provider page](README.md#providers) for its exact sources.

## Provider and pricing requests

Claude Code, Codex, and Grok make the same authenticated usage calls described in their provider
guides. OpenCode is local-only.

The shared pricing engine downloads public catalogs from GitHub and models.dev. Those requests carry
no usage values, logs, account details, or credentials.

## Local scan cache

To avoid re-reading unchanged Claude and Codex JSONL files, OpenUsage stores parsed usage events under:

```text
$XDG_DATA_HOME/openusage/log-scan-cache/
```

The default is `~/.local/share/openusage/log-scan-cache/`. Records contain the usage metadata needed
for local totals, not raw conversation text. They remain on the machine. Source records age out with
the history window, and identities unused for 35 days are removed.

OpenCode reads its local SQLite databases directly. Grok's current scanner reads its local JSONL log
without using the shared incremental scan cache.

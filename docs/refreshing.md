# Refreshing and Caching

## CLI

`openusage` is a one-shot process. It loads persisted snapshots, refreshes any enabled provider whose
snapshot is missing or at least five minutes old, prints `openusage.limits.v1` JSON, and exits.

```sh
openusage
openusage codex
openusage codex --force
```

`--force` bypasses the five-minute freshness check. Successful snapshots are persisted through the
core settings store and reused by later CLI or tray invocations.

## Tray

The persistent tray refreshes once at startup, then on its configured interval. The default is five
minutes; [Settings](settings.md#refresh) allows 1–1,440 minutes.

The dashboard header's refresh button and the tray menu's **Refresh Now** action run
`openusage --force`. The tray prevents overlapping refreshes. It accepts a usable limits envelope even
when the CLI exits with warnings.

## Local scan caches

Claude and Codex keep parsed JSONL events under
`$XDG_DATA_HOME/openusage/log-scan-cache/` (default
`~/.local/share/openusage/log-scan-cache/`). Entries are reused only while their source path, size,
modification time, and parser version still match. Pricing is applied after reading the cache, so price
changes do not require re-parsing unchanged logs.

## Failures and stale data

Failed provider refreshes appear as explicit errors. The cache only writes successful snapshots, so a
failure does not replace a last-good value with fabricated data.

The limits envelope marks a snapshot stale once its five-minute core freshness time has passed. The
GTK dashboard shows that state as a **Stale** badge. A hard failure running or decoding the CLI appears
as a **Refresh Error** card; an already loaded envelope remains available.

Metrics without a current scalar show **No data**.

# OpenCode

Tracks OpenCode-hosted Go and Zen usage from OpenCode's local data. It makes no provider network
request.

## What it tracks

| Metric | Meaning |
| --- | --- |
| Session | Observed local Go spend in a rolling 5-hour window against the $12 cap |
| Weekly | Observed local Go spend against the $30 weekly cap |
| Monthly | Observed local Go spend against the $60 cycle cap |
| Today / Yesterday / Last 30 Days | Local Go and Zen cost and token history |
| Usage Trend | Day-by-day local tokens |

The Go meters reflect usage recorded on this machine, so another machine's activity can make the real
account total higher.

## Local data

OpenUsage resolves the data directory in this order:

1. `$OPENCODE_DATA_DIR`
2. `$XDG_DATA_HOME/opencode`
3. `~/.local/share/opencode`

It reads `auth.json` to detect OpenCode Go and every `opencode*.db` SQLite database for usage. The
database glob includes release-channel files such as `opencode-next.db`.

OpenCode records per-message cost itself, so OpenUsage uses that value directly instead of the shared
pricing engine. Go cap meters sum `opencode-go`; history combines `opencode-go` and the Zen
`opencode` gateway. Nothing is sent elsewhere.

The stable `openusage.limits.v1` contract exposes the three Go cap resources, not spend-history periods
or charts.

## Troubleshooting

- **Everything has no data** — run OpenCode locally and confirm an `opencode*.db` file exists.
- **No Session / Weekly / Monthly** — those caps require a Go login or recent Go usage; Zen-only
  activity has no cap resources.
- **Could not read the local database** — stop OpenCode and retry, then check directory permissions.
- **Could not read `auth.json`** — check permissions or sign in to OpenCode Go again.
- **Numbers are lower than OpenCode's account view** — the caps are observed local usage, not an
  account-wide API response.

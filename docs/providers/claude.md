# Claude Code

Tracks Claude subscription limits using an existing Claude Code login.

## What it tracks

| Metric | Meaning |
| --- | --- |
| Session | 5-hour rolling-window usage |
| Weekly | 7-day usage |
| Sonnet | Separate weekly Sonnet limit when reported |
| Fable | Separate model-scoped Fable limit when reported |
| Extra Usage | Extra-usage spend against the monthly cap |
| Today / Yesterday / Last 30 Days | Local cost and token history |

The provider also carries a local usage-trend series in its normalized snapshot.

## Credentials

Sign in with Claude Code. OpenUsage checks Claude Code credentials in this order:

1. Claude Code entries in the freedesktop Secret Service keyring.
2. `~/.claude/.credentials.json`, or the equivalent under `$CLAUDE_CONFIG_DIR`.
3. `CLAUDE_CODE_OAUTH_TOKEN` as an inference-only fallback.

The environment token normally cannot read subscription limits because it lacks the profile scope. If
a file or keyring login can read live usage, that login wins and the environment token remains a
fallback. Rotated OAuth credentials are written back only when the source has not changed during the
refresh.

## Local spend

OpenUsage scans Claude Code JSONL under `projects/` in `~/.claude`,
`$XDG_CONFIG_HOME/claude`, or directories listed by `$CLAUDE_CONFIG_DIR`. Persisted `claude -p` runs
count; `--no-session-persistence` runs cannot because Claude Code writes no session log.

The Claude desktop app's agent mode keeps a separate `.claude` directory per session under
`~/.config/Claude/local-agent-mode-sessions/`. Those are scanned too, so agent-mode spend is not
missed. A card scoped to one account skips this walk entirely, so another account's sessions can
never be attributed to it.

Explicit event cost wins when present; otherwise token buckets are estimated through the shared
[model pricing](../pricing.md). Advisor usage is counted under the advisor model without counting its
parent twice. Days use the machine's local time zone. Raw logs and conversation text never leave the
machine.

The stable `openusage.limits.v1` contract exposes scalar limits, not spend-history periods or charts;
see [the resource table](../local-http-api.md#public-resources).

## Multiple accounts

Custom Claude config directories can become separate cards such as `claude@ab12cd34`. A custom
directory for the same account as the default card contributes additional log roots instead of
creating a duplicate. Requesting `openusage claude` returns every Claude account card.

## Troubleshooting

- **Not logged in** — run `claude` and sign in, then force a refresh.
- **Re-login for live usage** — the saved token can run inference but lacks profile access; sign in
  interactively with `claude`.
- **Updates blocked by Anthropic** — the usage endpoint is rate-limiting requests. Wait for the
  cooldown; repeated forced refreshes extend the problem.
- **No local spend data** — confirm Claude Code has recent JSONL under the resolved config
  directory.

## Network calls

Live limits use `GET https://api.anthropic.com/api/oauth/usage`. Claude Code OAuth refresh uses
`https://platform.claude.com/v1/oauth/token`. Authentication failures fall through to the next
credential source before the provider reports an error.

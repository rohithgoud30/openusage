# Codex

Tracks ChatGPT/Codex subscription limits using the Codex CLI login.

## What it tracks

| Metric | Meaning |
| --- | --- |
| Session | 5-hour rolling-window usage |
| Weekly | 7-day usage |
| Spark / Spark Weekly | Model-specific GPT-5.3-Codex-Spark windows when reported |
| Rate Limit Resets | Available on-demand reset credits and their expiries |
| Extra Usage | Flex-credit count and dollar value |
| Today / Yesterday / Last 30 Days | Local cost and token history |

## Credentials

Sign in with the Codex CLI. OpenUsage reads the same auth files, respecting `$CODEX_HOME`, with a
freedesktop Secret Service keyring fallback. OAuth tokens refresh automatically and rotate back into
their source file or keyring entry. API-key-only authentication cannot read subscription usage.

## Local spend

OpenUsage scans `sessions/` and `archived_sessions/` under `~/.codex` or each comma-separated
`$CODEX_HOME`. It derives per-turn usage from rollout JSONL, avoids double-counting history copied into
subagent and fork logs, and uses the service tier recorded in the session itself.

Token buckets are estimated through the shared [model pricing](../pricing.md). Published
long-context and fast/priority rates apply where supported. Days use the machine's local time zone,
and no log data leaves the machine.

The stable `openusage.limits.v1` contract exposes scalar limits and balances, not spend-history
periods; see [the resource table](../local-http-api.md#public-resources).

## Troubleshooting

- **Not logged in** — run `codex` and sign in.
- **API-key-only setup** — sign in with a ChatGPT account; an API key cannot read plan usage.
- **No local spend data** — confirm recent rollouts exist under the resolved Codex home.

## Network calls

Live limits use `GET https://chatgpt.com/backend-api/wham/usage`. Reset-credit expiries come from a
best-effort request to `/backend-api/wham/rate-limit-reset-credits`; if that fails, the embedded count
still appears without expiry details. OAuth refresh uses `auth.openai.com`.

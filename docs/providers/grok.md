# Grok

Tracks Grok Build usage using the Grok CLI login.

## What it tracks

| Metric | Meaning |
| --- | --- |
| Weekly | Shared weekly-pool usage and reset time |
| Extra Usage | Pay-as-you-go cap status |
| Today / Yesterday / Last 30 Days | Local estimated cost and token history |

Accounts that still report only the retired monthly-credit period have no weekly resource.

## Credentials

Sign in with `grok login`. OpenUsage reads `~/.grok/auth.json`, or the equivalent under
`$GROK_HOME`. Access tokens refresh before expiry, and rotated tokens are written back to that file.

## Local spend

OpenUsage reads `~/.grok/logs/unified.jsonl`, or `$GROK_HOME/logs/unified.jsonl`. It attributes token
events to the model selected by each CLI process and estimates cost through the shared
[model pricing](../pricing.md). No log data leaves the machine.

The stable `openusage.limits.v1` contract currently exposes the weekly scalar; status badges and
spend-history periods stay in the normalized snapshot rather than the limits envelope.

## Troubleshooting

- **Session expired** — run `grok login` again.
- **Weekly has no data** — the account may still use the older monthly billing period.
- **No local spend data** — use a Grok CLI version that writes token counts and confirm the unified
  log exists.

## Network calls

The weekly pool and pay-as-you-go state come from
`GET https://cli-chat-proxy.grok.com/v1/billing?format=credits`; the plan comes from `/v1/settings`.
Token refresh uses `auth.x.ai`.

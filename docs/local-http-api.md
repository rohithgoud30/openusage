# Limits JSON and Local HTTP Contract

The stable machine contract is `openusage.limits.v1`. On Linux, the shipped transport is the one-shot
CLI:

```sh
openusage
openusage codex
openusage codex --force
```

The Swift core also retains pure routing and serialization for the historical loopback routes below,
but the current Linux CLI and GTK tray do not start an HTTP listener. Consumers of this fork should
invoke `openusage` and read stdout.

## Routes retained by the core

When embedded behind a loopback transport, `LocalUsageAPI` responds to:

- `GET /v1/limits` — the limits envelope for enabled providers.
- `GET /v1/limits/:id` — the envelope for an exact provider ID or account-family ID, including
  disabled providers.
- `GET /v1/usage` — the deprecated UI-oriented snapshots for enabled providers.
- `GET /v1/usage/:id` — an array of matching snapshots.

Unknown providers return `404`; non-GET methods return `405`. `OPTIONS` returns `204`. The pure router
also defines `503` for a busy transport.

## Limits response shape

```jsonc
{
  "schema": "openusage.limits.v1",
  "generatedAt": "2026-07-13T01:40:00.000Z",
  "providers": {
    "codex": {
      "displayName": "Codex",
      "plan": "Pro 20x",
      "fetchedAt": "2026-07-13T01:39:30.000Z",
      "expiresAt": "2026-07-13T01:44:30.000Z",
      "stale": false,
      "resources": {
        "session": {
          "kind": "consumption",
          "unit": "percent",
          "used": 42,
          "limit": 100,
          "remaining": 58,
          "utilization": 0.42,
          "resetsAt": "2026-07-13T06:00:00.000Z",
          "windowSeconds": 18000
        },
        "credits": {
          "kind": "balance",
          "unit": "credits",
          "available": 821
        }
      }
    }
  },
  "spend": {
    "today": {
      "totalUSD": 9.1,
      "providers": [
        {
          "providerId": "claude",
          "displayName": "Claude",
          "amountUSD": 9.1,
          "tokens": 35800000,
          "estimated": true
        }
      ]
    },
    "yesterday": {
      "totalUSD": 3,
      "providers": [
        {
          "providerId": "codex",
          "displayName": "Codex",
          "amountUSD": 3,
          "tokens": 12000000,
          "estimated": false
        }
      ]
    },
    "last30Days": {
      "totalUSD": 210.5,
      "providers": [
        {
          "providerId": "claude",
          "displayName": "Claude",
          "amountUSD": 210.5,
          "tokens": 721000000,
          "estimated": true
        }
      ]
    }
  },
  "errors": []
}
```

`kind` is `consumption` (`used`) or `balance` (`available`). Bounded consumption also carries
`limit`, `remaining`, and a 0–1 `utilization`. Reset, window, expiry-list, and `estimated` fields
appear only when supplied. Missing values are omitted rather than invented as zero.

`expiresAt` is five minutes after `fetchedAt`; `stale` says whether that instant has passed. Refresh
failures appear in `errors` as
`{"providerId":"…","displayName":"…","message":"…"}`. A last-good provider snapshot can remain
available beside its error.

### Spend

The shipped CLI serves `spend` in the same `openusage.limits.v1` envelope. Its period keys are
`today`, `yesterday`, and `last30Days`. Each period contains `totalUSD` and an ordered `providers`
array with `providerId`, resolved `displayName`, `amountUSD`, `tokens`, and the always-present
`estimated` flag.

A provider appears only when it contributes dollars or tokens to that period. An empty period is
omitted, and when all three periods are empty the top-level `spend` key is omitted.

### Public resources

Only descriptor-backed scalars enter this contract:

| Provider | Resource keys |
| --- | --- |
| Claude | `session`, `weekly`, `sonnet`, `fable`, `extraUsage` |
| Codex | `session`, `weekly`, `spark`, `sparkWeekly`, `credits`, `creditValue`, `rateLimitResets` |
| Grok | `weekly` |
| OpenCode | `session`, `weekly`, `monthly` |

Charts, colors, subtitles, and layout stay out of `openusage.limits.v1`.

## Legacy usage shape

The retained `/v1/usage` serializer returns an array of provider snapshots with `providerId`,
`displayName`, optional `plan`, `fetchedAt`, and type-tagged `lines`. Line types are `progress`,
`text`, `badge`, and `barChart`. It exists for older integrations; new consumers should use the
limits envelope.

## Errors

```json
{ "error": "provider_not_found" }
```

Codes are `provider_not_found`, `not_found`, `method_not_allowed`, and `server_busy`.

## Privacy

The shipped CLI writes JSON only to its caller's stdout. The serializers never include credentials or
access tokens. Because this fork does not ship an HTTP listener, CORS is not currently applicable.

## Caching

Only successful refreshes replace cached snapshots. Failed refreshes remain explicit and do not
invent replacement values. See [Refreshing & caching](refreshing.md).

# Model Pricing

Claude, Codex, and Grok estimate local token spend through the shared pricing engine in
`Sources/OpenUsage/Pricing/`. OpenCode is the exception: its local records already contain
per-message cost, so OpenUsage uses those values directly.

## Sources

Prices are layered in this order, with the higher layer winning:

1. The OpenUsage pricing supplement.
2. LiteLLM's public model catalog.
3. models.dev as a gap filler.

Bundled resources make first-run and offline pricing possible. The core revalidates the LiteLLM and
models.dev catalogs about once an hour and stores fetched copies under:

```text
$XDG_DATA_HOME/openusage/pricing/
```

The default is `~/.local/share/openusage/pricing/`. Refreshes use ETags and never block a usage scan;
a scan uses the freshest catalog already available.

The supplement still contains Cursor-native entries such as `auto` and `composer-*` so historical
data and shared alias rules remain resolvable, even though the Cursor provider is unsupported on
Linux. It also carries active aliases and fast-variant multipliers used by Claude, Codex, and Grok.

## Model resolution

Resolution tries supplement aliases, exact catalog keys, fast-variant handling, then conservative
normalization for provider prefixes, dated suffixes, effort/thinking suffixes, and separator
differences. Fast variants without an explicit price or multiplier remain unpriced.

An unpriced model is excluded from dollar totals rather than silently priced at zero. Token counts
remain measured, but the estimate is incomplete until a catalog or supplement rule can resolve that
model.

## Cost calculation

The engine prices input, cache writes, cache reads, and output per usage event. It applies published
long-context tiers and fast-variant multipliers where supported. An explicit Claude `costUSD` value
wins over imputation. The result estimates API-rate value; it is not a subscription bill.

## Privacy

Pricing refreshes download public files from GitHub and models.dev. No provider usage, log content, or
credentials are included in those requests.

## Maintainer notes

- Edit `Sources/OpenUsage/Resources/pricing_supplement.json` for supplement prices, aliases, and
  multipliers. It ships bundled in the build; this fork does not publish it to `gh-pages`, so a
  change takes effect on the next local build rather than reaching installed copies over the air.
- The retained `.agents/skills/pricing-update/` workflow syncs Cursor-published supplement entries.
  Those entries remain historical/shared pricing data; they do not make Cursor a supported provider.
- Regenerate bundled LiteLLM/models.dev snapshots with
  `script/update_pricing_snapshots.sh` when explicitly doing snapshot maintenance.

# Dashboard

The desktop dashboard is a GTK4/libadwaita window titled **OpenUsage**. Closing it hides the window
without stopping the background tray process.

## Opening and refreshing

Open the dashboard by left-clicking the tray icon, choosing **Open Dashboard** from its menu, or
running:

```sh
openusage-tray --toggle
```

The refresh button in the header forces an immediate `openusage --force` read. The footer shows the
tray version and either **Updating…**, a countdown such as **Next update in 5m**, or
**Next update unavailable**. The tray menu also provides **Refresh Now**, **Settings**, and **Quit**.

## Total Spend card

The Total Spend card appears above provider cards when **Show Total Spend** is enabled in
[Settings](settings.md#general) and the CLI envelope contains provider spend data in at least one
period.

Its header is a menu button that defaults to **Cost** and offers, in order:

1. **Cost**
2. **Cost per MTok**
3. **Tokens**

The adjacent information icon has this tooltip:

> Spend is estimated from token counts and model pricing, not provider-billed figures.

The icon is visible only when at least one figure contributing to the selected period and metric is
estimated.

A segmented selector switches between **Today**, **Yesterday**, and **30 Days**. The body shows a
provider-colored donut with the selected period's total in the center and a legend ranked from
largest to smallest for the selected metric. Each legend row shows the provider's contribution. If
the selected period and metric have no positive contribution, the body instead says **No spend data
for this period.**

## Provider cards

Enabled providers appear in this order: Claude, Codex, Grok, OpenCode, then any other provider IDs
alphabetically. Each card header contains the provider icon and name, its plan when present, and a
**Stale** badge when the CLI envelope marks the snapshot past its five-minute freshness window.

The card body uses this order when the corresponding data exists:

1. Always-visible resource rows, including bounded, unbounded, and declared-but-missing metrics.
2. **Usage Trend**.
3. **Extra Usage**.
4. Hidden resource rows in an expandable on-demand section, followed by its chevron button.
5. **Today**, **Yesterday**, and **Last 30 Days** spend rows.
6. Provider quick-link buttons.

The merged **Extra Usage** row is reserved when both `creditValue` and `credits` resources are
present, or when either key is declared in `knownResources`. It shows whichever current money and
credit values are available, separated by ` · `, and otherwise says **No data**. A component hidden
in Customize is omitted from the merged value; the entire row is absent when both components are
hidden.

When the envelope has a spend block, all three spend rows are appended. Values use the form
`$X.XX · N tokens`, with compact token counts such as `1.5K`; a missing provider contribution or
period says **No data**. Quick-link labels come from the envelope's `links` array and gain a trailing
arrow, for example **Status ↗** or **Dashboard ↗**.

Provider failures remain visible as cards with an **Unavailable** row, the provider error, and any
supplied quick links. A failure running or decoding the CLI appears separately under
**Refresh Error** while an already loaded envelope remains visible.

## Rows

Provider resource rows use the following shapes.

### Bounded rows

A bounded consumption row has three lines:

- The title line can include the pacing note `~N% left at reset`. The note appears for Warning or
  Critical severity, or for healthy pacing too when **Always Show Pacing** is enabled.
- A full-width meter shows the configured Remaining or Used fraction. A vertical **pace tick** marks
  expected progress through the current usage window; Remaining mode mirrors that position.
- The bottom line shows `N% left` or `N% used` on the left and the reset label on the right.

Countdown reset labels use **Resets now**, **Resets in &lt;1m**, **Resets in Nm**,
**Resets in Nh Nm**, **Resets in Nh**, or **Resets in Nd Nh**. Exact Time mode uses forms such as
**Resets Aug 4 at 3:21 PM** or **Resets Aug 4 at 15:21**, according to **Time Format**. The current
**System** branch uses the 12-hour form.

### Unbounded and special rows

An unbounded balance or consumption metric has a value line and, when supplied, a context line. The
context can contain **Estimated**, the nearest expiry, or both separated by ` · `.

The `rateLimitResets` resource renders as **Rate Limit Resets** with a colored availability dot and
**N available**. A positive finite count uses the available color; zero or an invalid count uses the
unavailable color.

### No-data rows

When `knownResources` declares a metric but the current envelope has no resource entry, its row shows
the declared title and **— No data**. This keeps expected metrics visible without inventing a value.

### Usage Trend

The **Usage Trend** row renders the provider's dated token-volume history as a compact bar sparkline.
An empty or all-zero series shows **— No data**.

## Options menu

The dashboard footer has a GTK menu button labeled **Options**. Its items are:

1. **Customize**
2. **Settings**
3. A section separator
4. **About**
5. **Quit**

The menu button supplies its own dropdown indicator; the label itself is only **Options**.

## Customize window

**Options → Customize** opens a libadwaita preferences window titled **Customize OpenUsage**. It has
one expander row per known provider, split into **Always Visible** and **On Demand** metric buckets.
Before any customizable metrics have been discovered, it shows
**Refresh to discover customizable metrics**.

Each metric row has:

- A visibility switch. On moves the metric to the always-visible dashboard rows; off moves it behind
  the provider card's on-demand chevron.
- A star pin toggle with the tooltip **Pin this metric in the tray**.
- **Move metric up** and **Move metric down** buttons.

Every change is saved immediately. Reordering writes an explicit per-provider metric order to
`$XDG_CONFIG_HOME/openusage/tray.toml`; the order applies to dashboard rows and tray pins.

## About window

**Options → About** opens a libadwaita AboutWindow with:

- Application name **OpenUsage** and the tray's `CARGO_PKG_VERSION`.
- Comments: **Usage tracker for Claude, Codex, Grok, and OpenCode.**
- Developer credit: **An MIT fork of robinebers/openusage.**
- Copyright: **Copyright Robin Ebers**.
- The MIT license type.
- One **GitHub** link to <https://github.com/rohithgoud30/openusage>.

Its **Troubleshooting** details export `openusage-details.txt` and include the resolved paths in this
shape:

```text
Config:   <XDG config home>
Logs:     <XDG state home>
Settings: <XDG config home>/openusage/tray.toml
```

The details also list the four supported providers and note that the shell renders usage data from
the `openusage` CLI. **Share Screenshot** and **Check for Updates** are deliberately absent: this port
has neither screenshot sharing nor an update mechanism.

## Tray title, tooltip, and icon

Metrics pinned in the [Customize window](#customize-window) appear in the tray item's rendered icon,
title, and tooltip. The icon groups pinned values beside each provider glyph. The first available
pinned line becomes the title after `OpenUsage · `, and the tooltip description contains every
available pinned line. With no pins, the title is **OpenUsage** and the description is
**No metrics are pinned**.

The icon requires a running `org.kde.StatusNotifierWatcher`, such as the one provided by waybar or
Plasma. If none is present, OpenUsage logs the problem and keeps retrying.

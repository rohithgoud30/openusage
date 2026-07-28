# Dashboard

The desktop dashboard is a normal GTK4/libadwaita window titled **OpenUsage**. Closing it hides the
window without stopping the background tray process.

## Opening and refreshing

Open the dashboard by left-clicking the tray icon, choosing **Open Dashboard** from its menu, or
running:

```sh
openusage-tray --toggle
```

The header's refresh button forces an immediate usage refresh. Its menu opens
[Settings](settings.md). The tray menu also provides **Refresh Now**, **Settings**, and **Quit**.

## Provider cards

The window shows a scrollable group for each enabled provider. Claude, Codex, Grok, and OpenCode
appear first in that order; any other IDs follow alphabetically. A provider's plan appears below its
name when available, and a **Stale** badge marks a snapshot older than the five-minute freshness
window.

Each visible metric is an action row:

- Consumption metrics show the used and limit values, percentage, progress bar, and reset time when
  supplied.
- Balance metrics show the available amount and the nearest expiry when supplied.
- Estimated values are labeled **Estimated**.
- Missing values show **No data**.

Provider failures remain visible as a card with an **Unavailable** row and the error message. A failure
running the CLI appears separately as **Refresh Error**.

## Tray title and tooltip

Metrics pinned in [Settings](settings.md#providers-and-metrics) also appear in the tray item's title
and tooltip. The first pinned line becomes the title; the tooltip contains every available pinned
line. With no pins, it says **No metrics are pinned**.

The icon needs a running `org.kde.StatusNotifierWatcher`, such as the one provided by waybar or Plasma.
If none is present, OpenUsage logs the problem and keeps retrying.

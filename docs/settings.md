# Settings

The tray opens a libadwaita preferences window titled **OpenUsage Settings**. Open it from
**Options → Settings** in the dashboard or **Settings** in the tray menu. Its groups are General,
Notifications, Global Shortcut, Providers, and Advanced.

All configurable controls take effect in the running tray immediately and require no restart.

## General

| Setting | Behavior | When it applies |
| --- | --- | --- |
| **Launch at Login** | Enables XDG autostart by writing `$XDG_CONFIG_HOME/autostart/io.openusage.Tray.desktop`; disabling it removes that file. | Immediately |
| **Refresh Interval** | Sets the automatic refresh interval from 1 to 1,440 minutes. The default is 5 minutes. | Immediately |
| **Theme** | Selects **System**, **Light**, or **Dark** through libadwaita's style manager. The default is System. | Immediately |
| **Density** | Selects **Compact** or **Comfortable** dashboard spacing through the tray's CSS. The default is Comfortable. | Immediately |
| **Usage Display** | Shows bounded and unbounded consumption as **Remaining** or **Used**. The default is Remaining. | Immediately |
| **Always Show Pacing** | Shows healthy pacing notes as well as off-pace warnings. It is off by default. | Immediately |
| **Show Total Spend** | Shows or hides the Total Spend card above provider cards. It is on by default. | Immediately |
| **Time Format** | Selects **12-hour**, **24-hour**, or **System** formatting for exact reset times. The default is System. | Immediately |
| **Reset Times** | Selects **Countdown** or **Exact Time** reset labels. The default is Countdown. | Immediately |

Launch at Login updates the autostart file directly. The other General controls are saved
synchronously to the tray settings file. In the current reset-time formatter, **System** uses the
same 12-hour output branch as **12-hour**.

## Refresh

**Refresh Interval** controls automatic refreshes from 1 to 1,440 minutes. The default is 5 minutes,
and a new value is saved and used by the running tray immediately. Manual refreshes are described in
[Refreshing and Caching](refreshing.md#tray).

## Notifications

Quota alerts are delivered through the desktop notification service,
`org.freedesktop.Notifications`, over the session D-Bus.

| Setting | Settings subtitle | When it applies |
| --- | --- | --- |
| **Almost Out** | “Notify when remaining quota crosses below 10%” | Immediately |
| **Cutting It Close** | “Notify on a healthy-to-close pacing edge” | Immediately |
| **Will Run Out** | “Notify when pacing worsens into the running-out bucket” | Immediately |

All three switches are off by default. Each change is saved immediately; no restart or notification
service reconfiguration is required.

## Global Shortcut

**Toggle Dashboard** reports the state of the XDG `GlobalShortcuts` portal. If the portal accepts a
session request, the row says so; OpenUsage does not provide an in-app key recorder. If the portal is
unavailable, the row prints the compositor command to bind directly. For Hyprland:

```text
bind = SUPER, U, exec, openusage-tray --toggle
```

This row is status, not a configurable setting. See
[the desktop shell notes](linux-port.md#desktop-shell) for portal and desktop-file requirements.

## Providers and metrics

The **Providers** group has one switch per known provider. Turning a provider off immediately removes
its data card and error card from the dashboard; turning it on restores them. Providers default to
enabled, and each change is saved immediately. Before any provider has been discovered, the group
shows **Refresh to see providers here**.

Metric visibility, order, and tray pins are not configured in Settings. They live in the separate
[Customize window](dashboard.md#customize-window).

## Advanced

| Control | Behavior | When it applies |
| --- | --- | --- |
| **Log Level** | Selects **Error**, **Warn**, **Info**, or **Debug**. The default is Info. | Saved and passed to `logging::set_level` immediately |
| **Copy Log Path** | Copies `$XDG_STATE_HOME/openusage` to the clipboard. | On click |
| **Open Log Folder** | Creates `$XDG_STATE_HOME/openusage` if needed, then opens it in the default file manager. | On click |

None of these controls requires a restart.

## Historical settings absent by design

Four settings from the historical macOS application do not exist in this Linux port and are not
coming back:

- Sparkle update checks: Sparkle is macOS-only, and this fork has no in-app update mechanism.
- Anonymous product analytics: no telemetry ships in this fork, so there is nothing to toggle.
- Screen-share or screen-recording hiding: this was an AppKit/NSStatusItem behavior with no
  Linux/Wayland/StatusNotifierItem equivalent.
- Terminal-helper installer: this installed a macOS Terminal.app/iTerm shell integration and has no
  Linux target.

## Storage

Tray preferences are TOML at:

```text
$XDG_CONFIG_HOME/openusage/tray.toml
```

When `$XDG_CONFIG_HOME` is unset or relative, the default is
`~/.config/openusage/tray.toml`. Preference changes are written synchronously.

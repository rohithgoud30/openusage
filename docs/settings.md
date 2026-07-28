# Settings

The tray opens a separate libadwaita preferences window titled **OpenUsage Settings**. Open it from
the dashboard menu or the tray menu.

## Refresh

**Refresh Interval** controls automatic refreshes from 1 to 1,440 minutes. The default is 5 minutes.
Changing it is saved immediately.

## Global shortcut

**Toggle Dashboard** reports the state of the XDG `GlobalShortcuts` portal. If the portal accepts a
session request, the row says so; OpenUsage does not yet provide an in-app key recorder. If the portal
is unavailable, the row prints the compositor command to bind directly. For Hyprland:

```text
bind = SUPER, U, exec, openusage-tray --toggle
```

See [the desktop shell notes](linux-port.md#desktop-shell) for portal and desktop-file requirements.

## Providers and metrics

The **Providers** group has one switch per known provider. Turning a provider off removes it and its
errors from the dashboard.

Each enabled provider gets a `<Provider> Metrics` group:

- The metric's main switch controls whether it is visible in the dashboard.
- **Pin `<metric>`** controls whether its value appears in the tray title and tooltip.

Providers default to enabled. Newly discovered metrics default to visible and unpinned.

## Storage

Tray preferences are TOML at:

```text
$XDG_CONFIG_HOME/openusage/tray.toml
```

When `$XDG_CONFIG_HOME` is unset or relative, the default is
`~/.config/openusage/tray.toml`.

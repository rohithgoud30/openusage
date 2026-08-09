# Logging

The Swift core writes each accepted log line to stderr and to a grep-friendly rotating file.

## File location

```text
$XDG_STATE_HOME/openusage/OpenUsage.log
```

If `$XDG_STATE_HOME` is unset or relative, the path is
`~/.local/state/openusage/OpenUsage.log`.

```sh
less "${XDG_STATE_HOME:-$HOME/.local/state}/openusage/OpenUsage.log"
tail -f "${XDG_STATE_HOME:-$HOME/.local/state}/openusage/OpenUsage.log"
grep '\\[refresh\\]' "${XDG_STATE_HOME:-$HOME/.local/state}/openusage/OpenUsage.log"
```

The Rust tray logs separately to stderr, so launch `openusage-tray` from a terminal when diagnosing
its CLI, portal, or tray-host behavior.

## Levels

The core supports Error, Warning, Info, and Debug. Info is the default. The tray's
**Settings → Advanced** group separately exposes **Log Level** with Error, Warn, Info, and Debug; a
change is saved and passed to `logging::set_level` immediately.

Unreadable local usage logs warn once until they recover and fail again. Provider refreshes taking at
least ten seconds emit a Warning with their elapsed time.

## Tags

Common tags include `[refresh]`, `[cache]`, `[http]`, `[auth]`, `[keychain]`, `[config]`,
`[subprocess]`, and provider-specific tags such as `[plugin:claude]`.

`[keychain]` is the internal name of the shared credential abstraction; on Linux its implementation is
the freedesktop Secret Service.

## Redaction

Tokens, cookies, session secrets, and API keys are redacted before a line is written. Home-directory
paths are replaced with `[PATH]`. Response bodies are never logged in full; an HTTP failure may log a
redacted preview of at most 500 bytes at Debug level.

## Rotation

The live file is capped at about 10 MB. When it fills, it becomes `OpenUsage.1.log` and a new
`OpenUsage.log` starts, keeping disk use to about 20 MB across the two files.

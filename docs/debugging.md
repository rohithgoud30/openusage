# Debugging and Capturing Logs

## Run local builds

Build and run the one-shot CLI from the repository root:

```sh
swift build
.build/debug/openusage
.build/debug/openusage codex --force
```

The tray's development data source looks first for `.build/release/openusage`, then for `openusage`
on `PATH`. Build the release CLI before launching the tray from source:

```sh
swift build -c release

cd linux/tray
cargo build
./target/debug/openusage-tray
```

There is no hot reload. Stop and relaunch the tray after rebuilding it.

## Watch logs

Core log lines go to stderr and to:

```text
$XDG_STATE_HOME/openusage/OpenUsage.log
```

The default is `~/.local/state/openusage/OpenUsage.log`. Follow it while reproducing a problem:

```sh
tail -f "${XDG_STATE_HOME:-$HOME/.local/state}/openusage/OpenUsage.log"
```

The Rust tray writes diagnostics directly to stderr. Start it from a terminal to see CLI failures,
portal status, and StatusNotifierWatcher registration. See [Logging](logging.md) for levels,
redaction, tags, and rotation.

## Account log lines

Account discovery can emit lines such as:

- `accounts: claude default identity resolved (claude@<hash>)`
- `accounts: codex default identity unresolved — …`
- `stale account cache discarded for claude`
- `account identity read skipped for claude, codex: login shell cold and no shell-environment snapshot exists yet`

Hashes are stable account identifiers, not credentials. An unresolved identity does not prevent the
provider from refreshing; it only limits account-aware cache protection for that invocation.

## Tips

- **A provider is unavailable.** Run `openusage <provider> --force`, inspect stderr and the log, then
  check its page under `docs/providers/`.
- **The tray cannot find the CLI.** Build `.build/release/openusage` or install `openusage` on `PATH`.
- **The tray icon is missing.** Run the tray from a terminal. It reports when
  `org.kde.StatusNotifierWatcher` is absent and keeps retrying.
- **Nothing updates.** Use the dashboard refresh button or tray menu's **Refresh Now**, then see
  [Refreshing & caching](refreshing.md).
- **Inspect the machine contract.** `openusage | jq .` shows the same limits envelope consumed by the
  tray. The retained local HTTP routing contract is documented in
  [Limits JSON and local HTTP contract](local-http-api.md).

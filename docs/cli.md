# Command-Line Interface

`openusage` is a one-shot command for agents and scripts. It prints
[`openusage.limits.v1`](local-http-api.md#limits-response-shape) JSON and exits.

```sh
openusage                 # every enabled provider, refreshing missing or stale entries
openusage codex           # one provider
openusage codex --force   # bypass freshness, refresh, cache, print, exit
```

The command uses the same provider runtimes, authentication, pricing, and snapshot cache as the core.
Normal reads reuse snapshots less than five minutes old. `--force` performs a real provider refresh
regardless of cache age.

A provider argument is matched as a stable ID. A family ID such as `claude` names every account card
in that family. Unknown options or provider IDs exit with an error.

## Install on `PATH`

A source build places the release executable at `.build/release/openusage`. Either invoke it there or
link it into a directory already on `PATH`:

```sh
ln -s /absolute/path/to/openusage/.build/release/openusage ~/.local/bin/openusage
```

Use an absolute source path and ensure `~/.local/bin` is on `PATH`. The local Arch `PKGBUILD` under
`linux/packaging/` installs it as `/usr/bin/openusage`.

Exit codes are `0` for success, `2` for invalid arguments or an unknown provider, and `4` when a
refresh or local read has warnings or fails.

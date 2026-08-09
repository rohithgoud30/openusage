# OpenUsage

OpenUsage tracks AI coding subscription usage on Linux. It combines a one-shot Swift CLI with a
GTK4/libadwaita dashboard and StatusNotifierItem tray icon.

## Supported Providers

- **[Claude Code](docs/providers/claude.md)** — session and weekly limits, extra usage, and local spend
- **[Codex](docs/providers/codex.md)** — session and weekly limits, credits, reset credits, and local spend
- **[Grok](docs/providers/grok.md)** — weekly usage, pay-as-you-go status, and local spend
- **[OpenCode](docs/providers/opencode.md)** — local Go caps and Go/Zen spend from OpenCode's own logs

Other provider IDs remain visible but report an explicit unsupported-on-Linux error. See
[OpenUsage on Linux](docs/linux-port.md) for credential sources, limitations, XDG paths, and the full
platform story.

## Prerequisites

- Swift 6.2
- Rust and `pkg-config`
- GTK4 and libadwaita development packages for the tray

Arch Linux needs the documented `~/.local/bin/swift-linux` wrapper because Arch is not an officially
supported Swift platform. See [the prerequisite guide](docs/linux-port.md#prerequisites) for the
complete distro-specific setup.

## Install

Download the release artifacts from
[v0.1.0-linux](https://github.com/rohithgoud30/openusage/releases/tag/v0.1.0-linux).

For the AppImage:

```sh
chmod +x OpenUsage-x86_64.AppImage
./OpenUsage-x86_64.AppImage
```

For the Arch package:

```sh
sudo pacman -U openusage-0.1.0-1-x86_64.pkg.tar.zst
```

There is no auto-update. Reinstall a newer artifact to upgrade; see
[Limitations](docs/linux-port.md#limitations-compared-with-macos) and
[Releasing](docs/linux-port.md#releasing).

## Build From Source

As the source-only fallback, build the CLI and tray from this checkout:

```sh
swift build -c release

cd linux/tray
cargo build --release
cargo test
```

The binaries are `.build/release/openusage` and
`linux/tray/target/release/openusage-tray`. `linux/packaging/` contains an AppImage build script and an
Arch `PKGBUILD` for local packaging; the Arch package installs both binaries under `/usr/bin`.

## Usage

```sh
openusage                  # all enabled providers
openusage codex            # one provider
openusage codex --force    # bypass the shared five-minute cache

openusage-tray             # start the persistent tray process
openusage-tray --toggle    # show or hide its dashboard
openusage-tray --quit      # stop the running instance
openusage-tray --version
```

The CLI prints stable `openusage.limits.v1` JSON. The tray uses that same contract, refreshes in the
background, and offers its own GTK settings window. See the [CLI guide](docs/cli.md),
[dashboard](docs/dashboard.md), [settings](docs/settings.md), and
[limits schema](docs/local-http-api.md).

## Development

```sh
swift build
swift test

cd linux/tray
cargo build
cargo test
```

Linux CI builds and tests the Swift core, smoke-tests the CLI JSON, and formats, lints, builds, and
tests the Rust tray. For implementation details, see [architecture](docs/architecture.md),
[adding a provider](docs/adding-a-provider.md), and
[debugging and logs](docs/debugging.md).

## Documentation

The [documentation index](docs/README.md) links the current behavior and provider guides. Start with
[OpenUsage on Linux](docs/linux-port.md) for installation requirements, XDG paths, packaging, and
known limitations.

## Contributing

Issues are welcome. This is a personal Linux fork; discuss a change before investing in a pull
request. The OpenUsage name and logo remain covered by the [trademark policy](TRADEMARK.md).

## License

[MIT](LICENSE)

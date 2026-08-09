# OpenUsage on Linux

This branch is Linux-only. The macOS menu-bar app was removed rather than conditionally compiled, so
there are no platform `#if` branches in the package manifest and no Apple-only dependencies in the
graph. See [architecture.md](architecture.md) for the shared core's design.

The project is split in two:

- **`Sources/OpenUsage`** — the platform-neutral Swift core: provider runtimes, auth-file parsing, API
  clients, pricing, usage-log scanning, normalized models, snapshot serialization, and caching. Its
  Linux adapters live in `Sources/OpenUsage/Platform`.
- **`linux/tray`** — the GTK4/libadwaita desktop shell. It consumes the core through the CLI's stable
  JSON output, so the shell can be rebuilt or replaced without touching provider logic.

## Supported providers

| Provider | Credential source | Status |
| --- | --- | --- |
| Claude Code | `~/.claude/.credentials.json` (`claudeAiOauth`), `~/.claude.json`, Secret Service | Supported |
| Codex | `~/.codex/auth.json`, Secret Service | Supported |
| Grok | `~/.grok/auth.json` | Supported |
| OpenCode | `~/.local/share/opencode` | Supported |

Antigravity, Copilot, Cursor, Devin, OpenRouter, Pi, and ZAI read credentials from macOS-only stores
(the login keychain, or an Electron/VS Code `state.vscdb` at a macOS path). They are **not silently
dropped**: each stays visible in the provider list and returns an explicit "unsupported on Linux"
error naming the missing credential source, so the gap is visible rather than looking like a provider
that simply found nothing.

## Prerequisites

### Swift toolchain

Swift **6.2** is required (the manifest uses `swift-tools-version: 6.2` and Swift 6 language mode).

Distributions with an official toolchain can use [swift.org/install](https://www.swift.org/install/).
Arch Linux is not an officially supported platform, so install the Ubuntu 24.04 build and satisfy two
library-name differences:

```bash
# 1. Toolchain
mkdir -p ~/.local/share/swift-toolchains && cd ~/.local/share/swift-toolchains
curl -LO https://download.swift.org/swift-6.2.3-release/ubuntu2404/swift-6.2.3-RELEASE/swift-6.2.3-RELEASE-ubuntu24.04.tar.gz
tar xzf swift-6.2.3-RELEASE-ubuntu24.04.tar.gz
mv swift-6.2.3-RELEASE-ubuntu24.04 swift-6.2.3

# 2. Compatibility libraries Arch names differently (libxml2.so.2, ICU 74, ncurses)
#    The simplest source is the official Swift container image:
docker create --name swift-libs swift:6.2 /bin/true
mkdir -p ~/.local/share/swift-toolchains/compat-libs
for f in libxml2.so.2.9.14 libicuuc.so.74.2 libicui18n.so.74.2 libicudata.so.74.2 libncurses.so.6.4 libtinfo.so.6.4; do
  docker cp "swift-libs:/usr/lib/x86_64-linux-gnu/$f" ~/.local/share/swift-toolchains/compat-libs/
done
docker rm swift-libs
cd ~/.local/share/swift-toolchains/compat-libs
ln -sf libxml2.so.2.9.14 libxml2.so.2
for f in libicuuc libicui18n libicudata; do ln -sf $f.so.74.2 $f.so.74; done
ln -sf libncurses.so.6.4 libncurses.so.6
ln -sf libtinfo.so.6.4 libtinfo.so.6
```

Then use a wrapper so every invocation gets the right library path:

```bash
cat > ~/.local/bin/swift-linux <<'EOF'
#!/usr/bin/env bash
export LD_LIBRARY_PATH="$HOME/.local/share/swift-toolchains/compat-libs${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PATH="$HOME/.local/share/swift-toolchains/swift-6.2.3/usr/bin:$PATH"
exec "$HOME/.local/share/swift-toolchains/swift-6.2.3/usr/bin/swift" "$@"
EOF
chmod +x ~/.local/bin/swift-linux
```

Alternatively, build inside the official image and skip the shims entirely:

```bash
docker run --rm -v "$PWD:/src" -w /src swift:6.2 swift build
```

### System packages

| Purpose | Arch | Debian/Ubuntu |
| --- | --- | --- |
| Desktop shell | `gtk4 libadwaita` | `libgtk-4-dev libadwaita-1-dev` |
| Credential keyring | `libsecret gnome-keyring` | `libsecret-1-dev gnome-keyring` |
| Tray shell build | `rust pkgconf` | `rustup pkg-config` |

A running Secret Service provider (gnome-keyring, KWallet, or KeePassXC with Secret Service enabled)
is only needed for providers that keep credentials in a keyring. Claude Code, Codex, and Grok all
write credential files, so the keyring is a secondary source — if `secret-tool` is missing, the file
path still works and the keyring lookup reports a clear missing-dependency error instead of pretending
no credentials exist.

## Build and test

```bash
swift build                 # or: ~/.local/bin/swift-linux build
swift test
swift build -c release      # release CLI at .build/release/openusage
```

The tray shell:

```bash
cd linux/tray
cargo build --release
cargo test
```

## Application directories

The core follows the [XDG Base Directory specification](https://specifications.freedesktop.org/basedir-spec/latest/).
Each variable falls back to the standard default, and a relative value is ignored as the spec requires.

| Data | Variable | Default |
| --- | --- | --- |
| Cached snapshots, pricing catalogs, scan caches | `$XDG_DATA_HOME` | `~/.local/share/openusage` |
| Settings, layout, provider enablement | `$XDG_CONFIG_HOME` | `~/.config/openusage` |
| Transient downloads | `$XDG_CACHE_HOME` | `~/.cache/openusage` |
| Log files | `$XDG_STATE_HOME` | `~/.local/state/openusage` |

Settings written through `UserDefaults` persist to `$XDG_CONFIG_HOME/openusage.plist` (falling back to
`~/.config/openusage.plist`), because `Bundle.main.bundleIdentifier` is `nil` on Linux and the suite
name is a fixed constant instead. OpenUsage flushes each preferences write synchronously so short-lived
CLI runs leave their shared snapshot cache and other settings on disk before exiting.

Launch at login uses [XDG autostart](https://specifications.freedesktop.org/autostart-spec/latest/):
enabling it writes `$XDG_CONFIG_HOME/autostart/io.openusage.Tray.desktop`.

## Limitations compared with macOS

- **No auto-update.** Sparkle is macOS-only. Updates come from the package you installed (AppImage
  replacement, or `pacman`/AUR).
- **No iCloud usage sync.** The iCloud key-value store has no Linux equivalent; usage history is local
  to the machine.
- **No product analytics.** The PostHog iOS SDK does not build on Linux and was removed. Nothing is
  sent off the machine.
- **Seven providers unsupported** — see the table above.
- **Global shortcut support depends on the compositor.** See [the tray shell notes](#desktop-shell).
- **No proxy configuration yet.** `Network.framework`-based proxy support was removed; honoring
  `HTTP_PROXY`/`HTTPS_PROXY` is a follow-up.

## Desktop shell

The shell targets Wayland and is developed against Hyprland. Tray integration uses
StatusNotifierItem/AppIndicator, which Wayland bars such as waybar implement — a `StatusNotifierWatcher`
must be running on the session bus, otherwise the tray icon cannot appear and the shell reports that
explicitly rather than failing silently.

Wayland has no protocol for an application to grab a global shortcut on its own. Where the desktop
implements the XDG `GlobalShortcuts` portal, the shell registers through it; otherwise it reports the
environment as unsupported and you bind the shortcut in the compositor's own config. For Hyprland:

The shell registers its connection with the portal's host app registry
(`org.freedesktop.host.portal.Registry`) as `io.openusage.Tray`. The matching
`io.openusage.Tray.desktop` entry must be discoverable through `$XDG_DATA_DIRS`, with its `Exec=`
command available on `$PATH`.

```
bind = SUPER, U, exec, openusage-tray --toggle
```

## Packaging

Both artifacts are built from `linux/packaging`:

- **AppImage** — portable, bundles the GTK4 shell and the Swift CLI with the Swift runtime libraries.
- **Arch package** — `PKGBUILD` installing the CLI, the shell, a `.desktop` entry, and icons.

`linux/packaging/build-appimage.sh` writes
`linux/packaging/OpenUsage-x86_64.AppImage`. It uses `appimagetool` from `PATH`; when none is present,
set `APPIMAGETOOL` to an executable appimagetool binary. Because appimagetool is itself an AppImage,
the script adds `--appimage-extract-and-run` to the packaging invocation when its `--version` probe
fails, including on CI systems where FUSE is unavailable.

The Arch build runs from `linux/packaging` and writes
`openusage-0.1.0-1-x86_64.pkg.tar.zst` for the current `pkgver=0.1.0` and `pkgrel=1`.

## Releasing

This fork has no release CI. Build both artifacts locally with the existing packaging scripts, then
publish them by hand with the GitHub CLI:

```sh
linux/packaging/build-appimage.sh
(cd linux/packaging && makepkg -f)
gh release create v0.1.0-linux \
  linux/packaging/OpenUsage-x86_64.AppImage \
  linux/packaging/openusage-0.1.0-1-x86_64.pkg.tar.zst \
  --title "OpenUsage v0.1.0 for Linux" \
  --notes "First Linux release."
```

The first published release is
[v0.1.0-linux](https://github.com/rohithgoud30/openusage/releases/tag/v0.1.0-linux). Its assets are
`OpenUsage-x86_64.AppImage` and `openusage-0.1.0-1-x86_64.pkg.tar.zst`.

## Continuous integration

`.github/workflows/linux.yml` runs on pushes to `main` and `linux-port`, pull requests, and manual
`workflow_dispatch` runs. It has two jobs:

- **Swift core (build + test)** runs in the `swift:6.2` container, prints the Swift version, builds
  with tests, runs `swift test`, installs `jq`, builds the release CLI, and checks that a
  no-credentials invocation emits `openusage.limits.v1` JSON with exit status 0 or 4.
- **GTK4 tray shell** installs the GTK4, libadwaita, Secret Service, D-Bus, and pkg-config development
  packages, installs stable Rust with rustfmt and clippy, then runs `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo build --release`, and `cargo test`.

There is no release or publishing automation: this fork builds and tests only.

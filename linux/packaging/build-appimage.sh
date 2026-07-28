#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
APPDIR="$SCRIPT_DIR/AppDir"
OUTPUT="$SCRIPT_DIR/OpenUsage-x86_64.AppImage"
FALLBACK_APPIMAGETOOL="/tmp/claude-1000/-home-rohith-Developer-oss/79043824-fbe2-4f80-a492-92a8671e6f66/scratchpad/appimagetool"

if [[ "$APPDIR" != "$SCRIPT_DIR/AppDir" ]]; then
  echo "Refusing to clean an unexpected AppDir path: $APPDIR" >&2
  exit 1
fi
rm -rf -- "$APPDIR"
mkdir -p \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/lib" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps"

(
  cd "$REPO_ROOT/linux/tray"
  CARGO_NET_OFFLINE=true cargo build --release
)

if ! command -v swift >/dev/null 2>&1; then
  echo "Swift 6.2 is required. See docs/linux-port.md for Linux toolchain instructions." >&2
  exit 1
fi

SWIFT_STATIC=true
if ! (
  cd "$REPO_ROOT"
  swift build -c release --static-swift-stdlib
); then
  SWIFT_STATIC=false
  echo "Static Swift runtime build failed; retrying dynamically and bundling shared libraries." >&2
  (
    cd "$REPO_ROOT"
    swift build -c release
  )
fi

install -m755 \
  "$REPO_ROOT/.build/release/openusage" \
  "$APPDIR/usr/bin/openusage"
install -m755 \
  "$REPO_ROOT/linux/tray/target/release/openusage-tray" \
  "$APPDIR/usr/bin/openusage-tray"
install -m644 \
  "$SCRIPT_DIR/io.openusage.Tray.desktop" \
  "$APPDIR/usr/share/applications/io.openusage.Tray.desktop"
install -m644 \
  "$REPO_ROOT/assets/AppIcon.icon/Assets/dashboard-3-line.svg" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps/openusage-tray.svg"
cp "$SCRIPT_DIR/io.openusage.Tray.desktop" "$APPDIR/io.openusage.Tray.desktop"
cp \
  "$REPO_ROOT/assets/AppIcon.icon/Assets/dashboard-3-line.svg" \
  "$APPDIR/openusage-tray.svg"

copy_shared_libraries() {
  local binary="$1"
  local library
  while IFS= read -r library; do
    case "$library" in
      /lib*/ld-linux*|/lib*/libc.so.*|/lib*/libm.so.*|/lib*/libdl.so.*|/lib*/libpthread.so.*|/lib*/librt.so.*)
        continue
        ;;
    esac
    if [[ -f "$library" ]]; then
      cp -L "$library" "$APPDIR/usr/lib/"
    fi
  done < <(
    ldd "$binary" |
      awk '/=> \// { print $3 } /^[[:space:]]*\// { print $1 }' |
      sort -u
  )
}

# Bundle the GTK/libadwaita/dbus side of the tray. When Swift cannot link its
# runtime statically, bundle the CLI's remaining dynamic dependencies too.
copy_shared_libraries "$APPDIR/usr/bin/openusage-tray"
if [[ "$SWIFT_STATIC" == false ]]; then
  copy_shared_libraries "$APPDIR/usr/bin/openusage"
fi

cat >"$APPDIR/AppRun" <<'APP_RUN'
#!/usr/bin/env bash
set -euo pipefail
APPDIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
export LD_LIBRARY_PATH="$APPDIR/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PATH="$APPDIR/usr/bin${PATH:+:$PATH}"
exec "$APPDIR/usr/bin/openusage-tray" "$@"
APP_RUN
chmod +x "$APPDIR/AppRun"

if command -v appimagetool >/dev/null 2>&1; then
  APPIMAGETOOL="$(command -v appimagetool)"
elif [[ -x "$FALLBACK_APPIMAGETOOL" ]]; then
  # CI/dev fallback supplied by the orchestrator; real systems should place
  # appimagetool on PATH instead of relying on this temporary location.
  APPIMAGETOOL="$FALLBACK_APPIMAGETOOL"
else
  echo "appimagetool was not found on PATH or at the CI/dev fallback path." >&2
  exit 1
fi

ARCH=x86_64 "$APPIMAGETOOL" "$APPDIR" "$OUTPUT"
echo "Created $OUTPUT"

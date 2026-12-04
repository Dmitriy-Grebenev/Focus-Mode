#!/usr/bin/env bash
#
# Build a proper macOS .app bundle from the release binary.
#
#   ./packaging/macos/make-app.sh [target-triple] [version]
#
# Examples:
#   ./packaging/macos/make-app.sh aarch64-apple-darwin 1.0.0
#   ./packaging/macos/make-app.sh              # host target, version from Cargo.toml
#
# The bundle is written to dist/Focus Mode.app.
# If CODESIGN_IDENTITY is set, the app is signed with that Developer ID
# identity; otherwise it is ad-hoc signed (enough for local use, not for
# distribution without notarization).

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

TARGET="${1:-}"
if [ -z "$TARGET" ]; then
    TARGET="$(rustc -vV | awk '/^host:/ {print $2}')"
fi

VERSION="${2:-}"
if [ -z "$VERSION" ]; then
    VERSION="$(awk -F'"' '/^version[[:space:]]*=/ {print $2; exit}' Cargo.toml)"
fi

BIN="target/${TARGET}/release/focus-mode"
if [ ! -x "$BIN" ]; then
    echo "error: release binary not found at $BIN" >&2
    echo "       run: cargo build --release --target $TARGET" >&2
    exit 1
fi

APP="dist/Focus Mode.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

install -m 755 "$BIN" "$APP/Contents/MacOS/focus-mode"

sed "s/@VERSION@/${VERSION}/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"

install -m 644 packaging/macos/focus-mode.icns \
    "$APP/Contents/Resources/focus-mode.icns"

printf 'APPL????' > "$APP/Contents/PkgInfo"

if command -v codesign >/dev/null 2>&1; then
    if [ -n "${CODESIGN_IDENTITY:-}" ]; then
        echo "==> Signing with Developer ID: ${CODESIGN_IDENTITY}"
        codesign --force --deep --options runtime --timestamp \
            --sign "$CODESIGN_IDENTITY" "$APP"
    else
        echo "==> Ad-hoc signing (set CODESIGN_IDENTITY for distribution)"
        codesign --force --deep --sign - "$APP"
    fi
fi

echo "Created: $APP"

#!/usr/bin/env bash
#
# Install Focus Mode into the system (Linux / *BSD desktops).
#
#   ./install.sh                # install for the current user (no sudo)
#   sudo ./install.sh --system  # install system-wide (/usr/local & /usr/share)
#   ./install.sh --uninstall    # remove (add --system if installed system-wide)
#
# Builds the release binary if needed, installs the executable, the SVG + PNG
# icons (all sizes, so GNOME/KDE pick them up) and a .desktop entry.

set -euo pipefail

APP_ID="focus-mode"
BIN_NAME="focus-mode"
ICON_SIZES="16 24 32 48 64 128 256 512"

MODE="user"
ACTION="install"

for arg in "$@"; do
    case "$arg" in
        --system)    MODE="system" ;;
        --uninstall) ACTION="uninstall" ;;
        -h|--help)
            sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "Unknown argument: $arg" >&2
            exit 1
            ;;
    esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

if [ "$MODE" = "system" ]; then
    SUDO="sudo"
    BIN_DIR="/usr/local/bin"
    APP_DIR="/usr/share/applications"
    ICON_ROOT="/usr/share/icons/hicolor"
    METADATA_DIR="/usr/share/metainfo"
else
    SUDO=""
    BIN_DIR="${HOME}/.local/bin"
    DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
    APP_DIR="${DATA_DIR}/applications"
    ICON_ROOT="${DATA_DIR}/icons/hicolor"
    METADATA_DIR="${DATA_DIR}/metainfo"
fi

BIN_DEST="${BIN_DIR}/${BIN_NAME}"
DESKTOP_DEST="${APP_DIR}/${APP_ID}.desktop"
METADATA_DEST="${METADATA_DIR}/${APP_ID}.metainfo.xml"
SVG_DEST="${ICON_ROOT}/scalable/apps/${APP_ID}.svg"

refresh_caches() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        $SUDO update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -d "$ICON_ROOT" ]; then
        $SUDO gtk-update-icon-cache -f -t "$ICON_ROOT" >/dev/null 2>&1 || true
    fi
}

if [ "$ACTION" = "uninstall" ]; then
    $SUDO rm -f "$BIN_DEST" "$DESKTOP_DEST" "$METADATA_DEST" "$SVG_DEST"
    for n in $ICON_SIZES; do
        $SUDO rm -f "${ICON_ROOT}/${n}x${n}/apps/${APP_ID}.png"
    done
    refresh_caches
    echo "Focus Mode removed."
    exit 0
fi

# Prefer a local rebuild, but also work from a release tarball where only the
# prebuilt binary and assets are shipped.
BIN_SRC=""
if [ -f Cargo.toml ] && command -v cargo >/dev/null 2>&1; then
    echo "==> Building release binary (cargo build --release)…"
    cargo build --release
    BIN_SRC="target/release/${BIN_NAME}"
elif [ -x "target/release/${BIN_NAME}" ]; then
    echo "==> Using existing release binary"
    BIN_SRC="target/release/${BIN_NAME}"
elif [ -x "${SCRIPT_DIR}/${BIN_NAME}" ]; then
    echo "==> Using prebuilt binary"
    BIN_SRC="${SCRIPT_DIR}/${BIN_NAME}"
else
    echo "error: cargo not found and no prebuilt binary was found" >&2
    echo "       install Rust from https://rustup.rs or download a release build." >&2
    exit 1
fi

echo "==> Installing binary"
$SUDO mkdir -p "$BIN_DIR" "$APP_DIR" "$METADATA_DIR" "$ICON_ROOT/scalable/apps"
$SUDO install -m 755 "$BIN_SRC" "$BIN_DEST"

echo "==> Installing icons"
$SUDO install -m 644 "assets/${APP_ID}.svg" "$SVG_DEST"
for n in $ICON_SIZES; do
    src="assets/icons/${APP_ID}-${n}.png"
    if [ -f "$src" ]; then
        $SUDO mkdir -p "${ICON_ROOT}/${n}x${n}/apps"
        $SUDO install -m 644 "$src" "${ICON_ROOT}/${n}x${n}/apps/${APP_ID}.png"
    fi
done

# GTK needs an index.theme in the *user* hicolor dir to discover user icons.
if [ ! -f "$ICON_ROOT/index.theme" ] && [ -f /usr/share/icons/hicolor/index.theme ]; then
    $SUDO cp /usr/share/icons/hicolor/index.theme "$ICON_ROOT/index.theme"
fi

echo "==> Installing desktop entry"
VERSION="$(cat VERSION 2>/dev/null || true)"
if [ -z "$VERSION" ]; then
    VERSION="$(awk -F'"' '/^version[[:space:]]*=/ {print $2; exit}' Cargo.toml 2>/dev/null || true)"
fi
VERSION="${VERSION:-1.0.0}"

TMP_DESK="$(mktemp)"
sed "s|^Exec=.*|Exec=${BIN_DEST}|" "packaging/linux/${APP_ID}.desktop" > "$TMP_DESK"
$SUDO install -m 644 "$TMP_DESK" "$DESKTOP_DEST"
rm -f "$TMP_DESK"

if [ -f "packaging/linux/${APP_ID}.metainfo.xml" ]; then
    TMP_META="$(mktemp)"
    sed "s/@VERSION@/${VERSION}/g" "packaging/linux/${APP_ID}.metainfo.xml" > "$TMP_META"
    $SUDO install -m 644 "$TMP_META" "$METADATA_DEST"
    rm -f "$TMP_META"
fi

refresh_caches

echo
echo "Focus Mode installed:"
echo "  binary  : $BIN_DEST"
echo "  desktop : $DESKTOP_DEST"
echo "  metadata: $METADATA_DEST"
echo "  icons   : $ICON_ROOT (svg + png sizes)"

if [ "$MODE" = "user" ] && ! echo ":$PATH:" | grep -q ":${BIN_DIR}:"; then
    echo
    echo "NOTE: ${BIN_DIR} is not in your PATH. Add it to launch 'focus-mode'"
    echo "      from a terminal, e.g. append to ~/.bashrc:"
    echo "      export PATH=\"\$HOME/.local/bin:\$PATH\""
fi

echo
echo "Launch it from your application menu, or run: $BIN_DEST"
echo "(If the menu icon doesn't refresh immediately in GNOME, log out/in once.)"

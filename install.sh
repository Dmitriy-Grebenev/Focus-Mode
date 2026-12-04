#!/usr/bin/env bash
#
# Install Focus Mode into the system (Linux / *BSD desktops).
#
#   ./install.sh              # install for the current user (no sudo)
#   sudo ./install.sh --system   # install system-wide (in /usr/local & /usr/share)
#   ./install.sh --uninstall  # remove (add --system if installed system-wide)
#
# It builds the release binary if needed, installs the executable, the SVG
# icon and a .desktop entry so the app shows up in your application menu.

set -euo pipefail

APP_ID="focus-mode"
BIN_NAME="focus-mode"

MODE="user"
ACTION="install"

for arg in "$@"; do
    case "$arg" in
        --system)    MODE="system" ;;
        --uninstall) ACTION="uninstall" ;;
        -h|--help)
            sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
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
    ICON_DIR="/usr/share/icons/hicolor/scalable/apps"
else
    SUDO=""
    BIN_DIR="${HOME}/.local/bin"
    DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
    APP_DIR="${DATA_DIR}/applications"
    ICON_DIR="${DATA_DIR}/icons/hicolor/scalable/apps"
fi

BIN_DEST="${BIN_DIR}/${BIN_NAME}"
DESKTOP_DEST="${APP_DIR}/${APP_ID}.desktop"
ICON_DEST="${ICON_DIR}/${APP_ID}.svg"

refresh_desktop_db() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        $SUDO update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
    fi
}

if [ "$ACTION" = "uninstall" ]; then
    $SUDO rm -f "$BIN_DEST" "$DESKTOP_DEST" "$ICON_DEST"
    refresh_desktop_db
    echo "Focus Mode removed."
    echo "  $BIN_DEST"
    echo "  $DESKTOP_DEST"
    echo "  $ICON_DEST"
    exit 0
fi

# Rebuild if cargo is available (incremental), otherwise use a prebuilt binary.
if command -v cargo >/dev/null 2>&1; then
    echo "==> Building release binary (cargo build --release)…"
    cargo build --release
elif [ -x "target/release/${BIN_NAME}" ]; then
    echo "==> Using existing release binary"
else
    echo "error: cargo not found and no prebuilt binary at target/release/${BIN_NAME}" >&2
    echo "       install Rust from https://rustup.rs or download a release build." >&2
    exit 1
fi

echo "==> Installing binary"
$SUDO mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
$SUDO install -m 755 "target/release/${BIN_NAME}" "$BIN_DEST"

echo "==> Installing icon"
$SUDO install -m 644 "assets/${APP_ID}.svg" "$ICON_DEST"

echo "==> Installing desktop entry"
TMP_DESK="$(mktemp)"
sed "s|^Exec=.*|Exec=${BIN_DEST}|" "packaging/${APP_ID}.desktop" > "$TMP_DESK"
$SUDO install -m 644 "$TMP_DESK" "$DESKTOP_DEST"
rm -f "$TMP_DESK"

refresh_desktop_db

echo
echo "Focus Mode installed:"
echo "  binary : $BIN_DEST"
echo "  desktop: $DESKTOP_DEST"
echo "  icon   : $ICON_DEST"

if [ "$MODE" = "user" ] && ! echo ":$PATH:" | grep -q ":${BIN_DIR}:"; then
    echo
    echo "NOTE: ${BIN_DIR} is not in your PATH. Add it to launch 'focus-mode'"
    echo "      from a terminal, e.g. append to ~/.bashrc:"
    echo "      export PATH=\"\$HOME/.local/bin:\$PATH\""
fi

echo
echo "Launch it from your application menu, or run: $BIN_DEST"

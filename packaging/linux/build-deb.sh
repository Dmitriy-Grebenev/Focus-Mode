#!/usr/bin/env bash
#
# Build a Debian package for Focus Mode.
#
#   ./packaging/linux/build-deb.sh 1.0.0
#   ./packaging/linux/build-deb.sh 1.0.0 target/release/focus-mode dist
#
# Requirements: dpkg-deb (Debian/Ubuntu runner). The package installs to
# /usr, adds the desktop entry, hicolor icons and AppStream metadata, so the
# app appears in the application menu and software centers.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

VERSION="${1:-}"
if [ -z "$VERSION" ]; then
    echo "usage: $0 <version> [binary] [output-dir]" >&2
    exit 1
fi

BIN="${2:-target/release/focus-mode}"
OUT="${3:-dist}"
ARCH="${DEB_ARCH:-amd64}"
ICON_SIZES="16 24 32 48 64 128 256 512"

if [ ! -x "$BIN" ]; then
    echo "error: binary not found at $BIN" >&2
    exit 1
fi

if ! command -v dpkg-deb >/dev/null 2>&1; then
    echo "error: dpkg-deb is required to build the .deb" >&2
    exit 1
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

mkdir -p \
    "$STAGE/DEBIAN" \
    "$STAGE/usr/bin" \
    "$STAGE/usr/share/applications" \
    "$STAGE/usr/share/metainfo" \
    "$STAGE/usr/share/icons/hicolor/scalable/apps"

install -m 755 "$BIN" "$STAGE/usr/bin/focus-mode"

sed "s|^Exec=.*|Exec=focus-mode|" \
    packaging/linux/focus-mode.desktop \
    > "$STAGE/usr/share/applications/focus-mode.desktop"
chmod 644 "$STAGE/usr/share/applications/focus-mode.desktop"

sed "s/@VERSION@/${VERSION}/g" \
    packaging/linux/focus-mode.metainfo.xml \
    > "$STAGE/usr/share/metainfo/focus-mode.metainfo.xml"
chmod 644 "$STAGE/usr/share/metainfo/focus-mode.metainfo.xml"

install -m 644 assets/focus-mode.svg \
    "$STAGE/usr/share/icons/hicolor/scalable/apps/focus-mode.svg"

for n in $ICON_SIZES; do
    src="assets/icons/focus-mode-${n}.png"
    if [ -f "$src" ]; then
        dir="$STAGE/usr/share/icons/hicolor/${n}x${n}/apps"
        mkdir -p "$dir"
        install -m 644 "$src" "$dir/focus-mode.png"
    fi
done

cat > "$STAGE/DEBIAN/control" <<EOF
Package: focus-mode
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Maintainer: Dmitriy Grebenev <Dmitriy-Grebenev@users.noreply.github.com>
Homepage: https://github.com/Dmitriy-Grebenev/Focus-Mode
Depends: libc6, libgl1, libegl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxi6, libxcursor1, libxrandr2, libxinerama1, libwayland-client0, libdbus-1-3
Recommends: libayatana-appindicator3-1 | libappindicator3-1
Description: block distracting apps and stay focused
 Focus Mode freezes the apps that break your concentration. When a blocked
 app is launched it is frozen and an always-on-top popup asks whether to
 close it or take a short, time-boxed break.
 .
 Features include a global focus toggle, time-boxed breaks, a tray icon,
 statistics and English/Russian localization.
EOF
chmod 644 "$STAGE/DEBIAN/control"

cat > "$STAGE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
if command -v appstreamcli >/dev/null 2>&1; then
    appstreamcli refresh-cache --force || true
fi
exit 0
EOF
chmod 755 "$STAGE/DEBIAN/postinst"

cat > "$STAGE/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
exit 0
EOF
chmod 755 "$STAGE/DEBIAN/postrm"

mkdir -p "$OUT"
DEB="$OUT/focus-mode_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group --build "$STAGE" "$DEB" >/dev/null

echo "Created: $DEB"

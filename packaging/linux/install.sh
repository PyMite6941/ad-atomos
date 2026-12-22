#!/usr/bin/env bash
# Install Ad Atomos for the current user (no root) and add it to the app menu.
#
#   ./install.sh              from an unpacked download
#   ./install.sh PROGRAM      install this built program
#   ./install.sh --uninstall  remove it (your saved environments are kept)

set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
BIN="$HOME/.local/bin"
PROGRAM="$BIN/ad-atomos"
DESKTOP="$DATA/applications/ad-atomos.desktop"
ICON="$DATA/icons/hicolor/256x256/apps/ad-atomos.png"

if [ "${1:-}" = --uninstall ]; then
    rm -f "$PROGRAM" "$DESKTOP" "$ICON"
    echo "Ad Atomos removed."
    exit 0
fi

SOURCE="${1:-$HERE/ad-atomos}"
PNG="$HERE/ad-atomos.png"
[ -f "$PNG" ] || PNG="$HERE/../../assets/icon/ad-atomos-256.png"

mkdir -p "$BIN" "$(dirname "$DESKTOP")" "$(dirname "$ICON")"
# install(1) replaces the file, so updating works while the app is running.
install -m 755 "$SOURCE" "$PROGRAM"
install -m 644 "$PNG" "$ICON"
# A full path, because the desktop may not have ~/.local/bin on its PATH.
sed "s|^Exec=.*|Exec=\"$PROGRAM\"|" "$HERE/ad-atomos.desktop" >"$DESKTOP"
chmod 644 "$DESKTOP"
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$(dirname "$DESKTOP")" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -qtf "$DATA/icons/hicolor" || true
fi
echo "Installed. To pin it: find Ad Atomos in your app menu, right-click it, and choose Pin to Dash / Add to favourites / Pin to panel."

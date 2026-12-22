#!/usr/bin/env bash
# Build "Ad Atomos.app" around a compiled program.
#
#   packaging/macos/make-app.sh PROGRAM OUTPUT_FOLDER

set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROGRAM="$1"
APP="$2/Ad Atomos.app"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$HERE/../../Cargo.toml" | head -n 1)"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$PROGRAM" "$APP/Contents/MacOS/ad-atomos"
chmod 755 "$APP/Contents/MacOS/ad-atomos"
cp "$HERE/ad-atomos.icns" "$HERE/../../LICENSE" "$APP/Contents/Resources/"
sed "s/@VERSION@/$VERSION/" "$HERE/Info.plist" >"$APP/Contents/Info.plist"
# Ad-hoc signature: required to run at all on Apple silicon.
codesign --force --sign - "$APP"
echo "$APP"

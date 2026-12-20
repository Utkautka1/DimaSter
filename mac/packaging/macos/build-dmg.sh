#!/bin/sh
# Create a compressed .dmg image from DimaSter.app using hdiutil.
set -eu

VERSION="${1:-2.2.0}"
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)"
ARCH="${2:-$(uname -m)}"
APP_PATH="${3:-$ROOT/target/macos/DimaSter.app}"
OUT_DIR="${4:-$ROOT/target/macos}"
DMG_PATH="$OUT_DIR/DimaSter-${VERSION}-${ARCH}.dmg"

if [ ! -d "$APP_PATH" ]; then
    echo "Error: app bundle not found at $APP_PATH" >&2
    exit 1
fi

STAGING="$(mktemp -d)"
trap 'rm -rf -- "$STAGING"' EXIT INT TERM

cp -R "$APP_PATH" "$STAGING/DimaSter.app"
ln -s /Applications "$STAGING/Applications"

mkdir -p -- "$OUT_DIR"
rm -f -- "$DMG_PATH"

hdiutil create \
    -volname "DimaSter" \
    -srcfolder "$STAGING" \
    -ov \
    -format UDZO \
    "$DMG_PATH"

echo "Built: $DMG_PATH"

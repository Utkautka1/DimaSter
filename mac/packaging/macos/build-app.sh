#!/bin/sh
# Assemble DimaSter.app bundle from a built macOS binary.
set -eu

VERSION="${1:-2.2.0}"
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)"
BIN_PATH="${2:-$ROOT/target/release/dimaster}"
OUT_DIR="${3:-$ROOT/target/macos}"
APP="$OUT_DIR/DimaSter.app"
ICON_SRC="$ROOT/assets/dimaster.png"
TERMINFO_SRC="$ROOT/assets/dimaster.terminfo"
PLIST_IN="$ROOT/packaging/macos/Info.plist.in"

if [ ! -f "$BIN_PATH" ]; then
    echo "Error: binary not found at $BIN_PATH" >&2
    exit 1
fi

if [ ! -f "$ICON_SRC" ]; then
    echo "Error: icon source not found at $ICON_SRC" >&2
    exit 1
fi

WORK_TMP="$(mktemp -d)"
trap 'rm -rf -- "$WORK_TMP"' EXIT INT TERM

ICONSET="$WORK_TMP/DimaSter.iconset"
mkdir -p -- "$ICONSET"

# Generate standard macOS iconset resolutions from assets/dimaster.png.
for size in 16 32 128 256 512; do
    double=$((size * 2))
    sips -z "$size" "$size" "$ICON_SRC" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
    sips -z "$double" "$double" "$ICON_SRC" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done

rm -rf -- "$APP"
mkdir -p -- "$APP/Contents/MacOS" "$APP/Contents/Resources"

install -m 755 "$BIN_PATH" "$APP/Contents/MacOS/dimaster"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/DimaSter.icns"

if [ -f "$TERMINFO_SRC" ]; then
    install -m 644 "$TERMINFO_SRC" "$APP/Contents/Resources/dimaster.terminfo"
fi

sed "s/@VERSION@/${VERSION}/g" "$PLIST_IN" > "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"

# Ad-hoc signature so macOS allows running the locally built bundle.
codesign --force --deep --sign - "$APP"

echo "Built: $APP"

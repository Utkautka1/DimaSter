#!/bin/sh
# Обновляет pkgver, sha256sums (для -bin) и .SRCINFO в packaging/aur/.
set -eu

VERSION="${1:?использование: update.sh <version> [tarball_or_sha256]}"
TAR_OR_SHA="${2:-}"
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)"
SRC_PKG="$ROOT/packaging/aur/PKGBUILD"
BIN_PKG="$ROOT/packaging/aur/dimaster-bin/PKGBUILD"

update_ver() {
    sed -i -E "s/^pkgver=.*/pkgver=${VERSION}/; s/^pkgrel=.*/pkgrel=1/" "$1"
}

update_ver "$SRC_PKG"
update_ver "$BIN_PKG"

BIN_SHA="SKIP"
if [ -n "$TAR_OR_SHA" ]; then
    if [ -f "$TAR_OR_SHA" ]; then
        BIN_SHA="$(sha256sum "$TAR_OR_SHA" | awk '{print $1}')"
    else
        BIN_SHA="$TAR_OR_SHA"
    fi
    sed -i -E "s/^sha256sums=.*/sha256sums=('${BIN_SHA}')/" "$BIN_PKG"
else
    cur="$(sed -nE "s/^sha256sums=\('([^']+)'\)/\1/p" "$BIN_PKG" | head -n1)"
    [ -n "$cur" ] && BIN_SHA="$cur"
fi

cat > "$ROOT/packaging/aur/.SRCINFO" <<EOF
pkgbase = dimaster
	pkgdesc = Linux terminal emulator with Lua configuration and graphics protocols
	pkgver = ${VERSION}
	pkgrel = 1
	url = https://github.com/Utkautka1/DimaSter
	arch = x86_64
	license = MIT
	makedepends = cargo
	makedepends = rust
	depends = fontconfig
	depends = libxkbcommon
	depends = wayland
	depends = libx11
	depends = libxcb
	depends = vulkan-icd-loader
	optdepends = ffmpeg: video and extra image formats in icat / Kitty protocol
	source = dimaster-${VERSION}.tar.gz::https://github.com/Utkautka1/DimaSter/archive/refs/tags/v${VERSION}.tar.gz
	sha256sums = SKIP

pkgname = dimaster
EOF

cat > "$ROOT/packaging/aur/dimaster-bin/.SRCINFO" <<EOF
pkgbase = dimaster-bin
	pkgdesc = Linux terminal emulator with Lua configuration and graphics protocols (prebuilt binary)
	pkgver = ${VERSION}
	pkgrel = 1
	url = https://github.com/Utkautka1/DimaSter
	arch = x86_64
	license = MIT
	depends = fontconfig
	depends = libxkbcommon
	depends = wayland
	depends = libx11
	depends = libxcb
	depends = vulkan-icd-loader
	optdepends = ffmpeg: video and extra image formats in icat / Kitty protocol
	provides = dimaster
	conflicts = dimaster
	source = dimaster-bin-${VERSION}.tar.gz::https://github.com/Utkautka1/DimaSter/releases/download/v${VERSION}/dimaster-linux-x86_64.tar.gz
	sha256sums = ${BIN_SHA}

pkgname = dimaster-bin
EOF

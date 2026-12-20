#!/bin/sh
# DimaSter installer for macOS (Apple Silicon & Intel).
#
# One-command install (downloads prebuilt release .app, no Rust needed):
#   curl -fsSL https://raw.githubusercontent.com/Utkautka1/DimaSter/main/mac/install-macos.sh | sh
#
# Options:
#   ./install-macos.sh --uninstall  remove DimaSter.app and CLI symlink (keeps ~/.config/dimaster)
#   DIMASTER_VERSION=2.2.0 sh install-macos.sh  install a specific release version
set -eu

REPO="Utkautka1/DimaSter"
APP_NAME="DimaSter.app"

pick_app_dir() {
    if [ -w "/Applications" ]; then
        printf '%s\n' "/Applications"
    else
        printf '%s\n' "$HOME/Applications"
    fi
}

pick_bin_dir() {
    if [ -d "/opt/homebrew/bin" ] && [ -w "/opt/homebrew/bin" ]; then
        printf '%s\n' "/opt/homebrew/bin"
    elif [ -d "/usr/local/bin" ] && [ -w "/usr/local/bin" ]; then
        printf '%s\n' "/usr/local/bin"
    else
        printf '%s\n' "$HOME/.local/bin"
    fi
}

detect_arch() {
    case "$(uname -m)" in
        arm64|aarch64) printf '%s\n' "aarch64" ;;
        x86_64) printf '%s\n' "x86_64" ;;
        *)
            echo "Unsupported architecture: $(uname -m)" >&2
            exit 1
            ;;
    esac
}

latest_version() {
    if [ -n "${DIMASTER_VERSION:-}" ]; then
        printf '%s\n' "${DIMASTER_VERSION#v}"
        return
    fi
    curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
        | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"v\([^"]*\)".*/\1/p' \
        | head -n 1
}

uninstall() {
    app_dir="$(pick_app_dir)"
    bin_dir="$(pick_bin_dir)"
    rm -rf -- "$app_dir/$APP_NAME" "$HOME/Applications/$APP_NAME"
    rm -f -- "$bin_dir/dimaster" "$HOME/.local/bin/dimaster"
    echo "DimaSter removed (config in ~/.config/dimaster kept)."
}

install_terminfo() {
    terminfo="$1/Contents/Resources/dimaster.terminfo"
    if [ -f "$terminfo" ] && command -v tic >/dev/null 2>&1; then
        tic -x "$terminfo" >/dev/null 2>&1 || true
    fi
}

install_app() {
    if [ "$(uname -s)" != "Darwin" ]; then
        echo "This installer is for macOS only." >&2
        exit 1
    fi
    arch="$(detect_arch)"
    version="$(latest_version)"
    if [ -z "$version" ]; then
        echo "Failed to determine latest release version from $REPO." >&2
        exit 1
    fi
    url="https://github.com/$REPO/releases/download/v${version}/DimaSter-${version}-${arch}.app.zip"
    tmp="$(mktemp -d)"
    trap 'rm -rf -- "$tmp"' EXIT

    echo "Downloading DimaSter v${version} (${arch})..."
    curl -fsSL "$url" -o "$tmp/dimaster.app.zip"
    ditto -x -k "$tmp/dimaster.app.zip" "$tmp/extract"

    app_dir="$(pick_app_dir)"
    bin_dir="$(pick_bin_dir)"
    mkdir -p -- "$app_dir" "$bin_dir"
    rm -rf -- "$app_dir/$APP_NAME"
    mv -- "$tmp/extract/$APP_NAME" "$app_dir/$APP_NAME"
    xattr -dr com.apple.quarantine "$app_dir/$APP_NAME" >/dev/null 2>&1 || true
    ln -sf -- "$app_dir/$APP_NAME/Contents/MacOS/dimaster" "$bin_dir/dimaster"
    install_terminfo "$app_dir/$APP_NAME"

    echo "Installed $app_dir/$APP_NAME"
    echo "CLI symlink: $bin_dir/dimaster"
    case ":$PATH:" in
        *":$bin_dir:"*) ;;
        *) echo "Add $bin_dir to your PATH to run 'dimaster' from any shell." ;;
    esac
}

case "${1:-}" in
    --uninstall) uninstall ;;
    "") install_app ;;
    *)
        echo "Usage: $0 [--uninstall]" >&2
        exit 1
        ;;
esac

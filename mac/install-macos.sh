#!/bin/sh
# DimaSter installer for macOS (Apple Silicon & Intel).
#
# One-command install (downloads prebuilt release .app, no Rust needed):
#   curl -fsSL https://raw.githubusercontent.com/Utkautka1/DimaSter/main/mac/install-macos.sh | sh
#
# Options:
#   ./install-macos.sh --uninstall  remove DimaSter.app and CLI symlink (keeps ~/.config/dimaster)
#   DIMASTER_VERSION=2.2.0 sh install-macos.sh  install a specific release version
#   DIMASTER_NO_EXTRAS=1 sh install-macos.sh    skip JetBrainsMono Nerd Font and native prompt
set -eu

REPO="Utkautka1/DimaSter"
APP_NAME="DimaSter.app"
FONT_NAME="JetBrainsMono Nerd Font"
FONT_BASE="https://github.com/ryanoasis/nerd-fonts/releases/latest/download"
MAC_FONT_DIR="$HOME/Library/Fonts"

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
    target_arch="$1"
    if [ -n "${DIMASTER_VERSION:-}" ]; then
        printf '%s\n' "${DIMASTER_VERSION#v}"
        return
    fi
    # 1. Пробуем последний стабильный релиз, только если в нём есть macOS-архив нужной архитектуры.
    stable="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" 2>/dev/null || true)"
    ver="$(printf '%s' "$stable" | tr ',' '\n' | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"v\([^"]*\)".*/\1/p' | head -n 1)"
    if [ -n "$ver" ] && printf '%s' "$stable" | grep -q "DimaSter-${ver}-${target_arch}\.app\.zip"; then
        printf '%s\n' "$ver"
        return
    fi
    # 2. Иначе ищем самый свежий релиз или pre-release (включая v*-macos.*) с нужным .app.zip.
    curl -fsSL "https://api.github.com/repos/$REPO/releases?per_page=30" 2>/dev/null \
        | tr ',' '\n' \
        | sed -n 's/.*"name"[[:space:]]*:[[:space:]]*"DimaSter-\([^"]*\)-'"${target_arch}"'\.app\.zip".*/\1/p' \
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

check_sum() {
    [ -n "$2" ] && [ "$(shasum -a 256 "$1" | awk '{ print $1 }')" = "$2" ]
}

fetch_font() {
    curl -fsSL "$FONT_BASE/JetBrainsMono.tar.xz" -o "$1/font.tar.xz" || return 1
    curl -fsSL "$FONT_BASE/SHA-256.txt" -o "$1/sums" || return 1
    sum="$(awk '$2 == "JetBrainsMono.tar.xz" { print $1 }' "$1/sums")"
    check_sum "$1/font.tar.xz" "$sum" || return 1
    mkdir -p -- "$MAC_FONT_DIR" "$1/fonts" || return 1
    tar -xJf "$1/font.tar.xz" -C "$1/fonts" || return 1
    find "$1/fonts" -type f \( -name '*.ttf' -o -name '*.otf' \) \
        -exec cp -f -- {} "$MAC_FONT_DIR/" \; || return 1
}

install_font() {
    if ls "$MAC_FONT_DIR"/JetBrainsMonoNerdFont* "/Library/Fonts"/JetBrainsMonoNerdFont* >/dev/null 2>&1; then
        return 0
    fi
    echo "Downloading $FONT_NAME..."
    font_tmp="$(mktemp -d)"
    fetch_font "$font_tmp" || echo "Font not installed: download or checksum failed." >&2
    rm -rf -- "$font_tmp"
}

prompt_target() {
    case "$(basename "${SHELL:-}")" in
        zsh)
            PROMPT_RC="$HOME/.zshrc"
            PROMPT_LINE='[ "${TERM_PROGRAM:-}" = "dimaster" ] && command -v dimaster >/dev/null 2>&1 && eval "$(dimaster prompt init zsh)" && eval "$(dimaster history init zsh)"'
            ;;
        bash)
            PROMPT_RC="$HOME/.bashrc"
            PROMPT_LINE='[ "${TERM_PROGRAM:-}" = "dimaster" ] && command -v dimaster >/dev/null 2>&1 && eval "$(dimaster prompt init bash)" && eval "$(dimaster history init bash)"'
            ;;
        fish)
            PROMPT_RC="${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish"
            PROMPT_LINE='if test "$TERM_PROGRAM" = "dimaster"; and type -q dimaster; dimaster prompt init fish | source; dimaster history init fish | source; end'
            ;;
        *)
            PROMPT_RC=""
            PROMPT_LINE=""
            ;;
    esac
}

ensure_path_in_rc() {
    bin_dir="$1"
    prompt_target
    [ -n "$PROMPT_RC" ] || return 0
    case ":$PATH:" in
        *":$bin_dir:"*) return 0 ;;
    esac
    if [ -f "$PROMPT_RC" ] && grep -qF "$bin_dir" "$PROMPT_RC"; then
        return 0
    fi
    mkdir -p -- "$(dirname "$PROMPT_RC")"
    case "$(basename "${SHELL:-}")" in
        fish) printf '\n# DimaSter CLI\nfish_add_path "%s"\n' "$bin_dir" >>"$PROMPT_RC" ;;
        *) printf '\n# DimaSter CLI\nexport PATH="%s:$PATH"\n' "$bin_dir" >>"$PROMPT_RC" ;;
    esac
    echo "Added $bin_dir to PATH in $PROMPT_RC."
}

enable_native_prompt() {
    prompt_target
    [ -n "$PROMPT_RC" ] || return 0
    if [ -f "$PROMPT_RC" ] && grep -q "dimaster prompt init" "$PROMPT_RC"; then
        return 0
    fi
    if ! (: </dev/tty) 2>/dev/null; then
        echo "Native prompt ready. Add to $PROMPT_RC:"
        echo "  $PROMPT_LINE"
        return 0
    fi
    printf "Enable native DimaSter prompt (replaces starship) in %s? [Y/n]: " "$PROMPT_RC" >/dev/tty
    IFS= read -r answer </dev/tty || return 0
    case "$answer" in
        [nN]*) echo "Skipped. You can add later to $PROMPT_RC: $PROMPT_LINE" ;;
        *)
            mkdir -p -- "$(dirname "$PROMPT_RC")"
            printf "\n# DimaSter native prompt\n%s\n" "$PROMPT_LINE" >>"$PROMPT_RC"
            echo "Added native prompt to $PROMPT_RC."
            ;;
    esac
}

install_extras() {
    [ -z "${DIMASTER_NO_EXTRAS:-}" ] || return 0
    install_font
    enable_native_prompt
}

# Создаёт настройки по умолчанию сразу, не дожидаясь первого окна; существующий конфиг не трогается.
create_config() {
    config="${XDG_CONFIG_HOME:-$HOME/.config}/dimaster/init.lua"
    [ ! -e "$config" ] || return 0
    answers=/dev/null
    if (: </dev/tty) 2>/dev/null; then
        answers=/dev/tty
    fi
    "$1/Contents/MacOS/dimaster" --setup <"$answers" ||
        echo "Settings will be created on first launch." >&2
}

install_app() {
    if [ "$(uname -s)" != "Darwin" ]; then
        echo "This installer is for macOS only." >&2
        exit 1
    fi
    arch="$(detect_arch)"
    version="$(latest_version "$arch")"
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
    ensure_path_in_rc "$bin_dir"
    install_extras
    create_config "$app_dir/$APP_NAME"
    case ":$PATH:" in
        *":$bin_dir:"*) ;;
        *) echo "Restart your shell or run: export PATH=\"$bin_dir:\$PATH\"" ;;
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

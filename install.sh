#!/bin/sh
# DimaSter installer for the current user (no root required).
#
# One-command install (downloads prebuilt release binary, no Rust needed):
#   curl -fsSL https://raw.githubusercontent.com/Utkautka1/DimaSter/main/install.sh | sh
#
# Local checkout options:
#   ./install.sh              build from source and install
#   ./install.sh --binary     download prebuilt release binary
#   ./install.sh --uninstall  remove binary, desktop entry and icon (keeps ~/.config/dimaster)
#
# Also installs JetBrainsMono Nerd Font and offers to enable native `dimaster prompt`
# (set DIMASTER_NO_EXTRAS=1 to skip) and creates the default settings.
set -eu

REPO="Utkautka1/DimaSter"
BIN_DIR="$HOME/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APPS_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/scalable/apps"
PNG_DIR="$DATA_DIR/icons/hicolor/128x128/apps"

uninstall() {
    rm -f -- "$BIN_DIR/dimaster" "$APPS_DIR/dimaster.desktop" "$ICON_DIR/dimaster.svg" "$PNG_DIR/dimaster.png"
    refresh_caches
    echo "DimaSter removed (config in ~/.config/dimaster kept)."
}

# без этого панели и меню могут не увидеть новый значок до перезахода
refresh_caches() {
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "$DATA_DIR/icons/hicolor" >/dev/null 2>&1 || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
    fi
    for rebuild in kbuildsycoca6 kbuildsycoca5; do
        if command -v "$rebuild" >/dev/null 2>&1; then
            "$rebuild" >/dev/null 2>&1 || true
            break
        fi
    done
}

write_desktop() {
    mkdir -p -- "$APPS_DIR"
    cat > "$APPS_DIR/dimaster.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=DimaSter
Comment=GPU-accelerated terminal emulator with Lua configuration
Exec=$BIN_DIR/dimaster
Icon=dimaster
Categories=System;TerminalEmulator;
StartupWMClass=dimaster
DESKTOP
}

# --- Дополнения: шрифт и нативное приглашение dimaster prompt ---
# DIMASTER_NO_EXTRAS=1 отключает. Сбой загрузки не отменяет установку терминала.

FONT_NAME="JetBrainsMono Nerd Font"
FONT_BASE="https://github.com/ryanoasis/nerd-fonts/releases/latest/download"

# check_sum файл ожидаемая_сумма: без суммы файл не принимается
check_sum() {
    [ -n "$2" ] && [ "$(sha256sum "$1" | cut -d' ' -f1)" = "$2" ]
}

fetch_font() {
    curl -fsSL "$FONT_BASE/JetBrainsMono.tar.xz" -o "$1/font.tar.xz" || return 1
    curl -fsSL "$FONT_BASE/SHA-256.txt" -o "$1/sums" || return 1
    sum="$(awk '$2 == "JetBrainsMono.tar.xz" { print $1 }' "$1/sums")"
    check_sum "$1/font.tar.xz" "$sum" || return 1
    mkdir -p -- "$DATA_DIR/fonts/JetBrainsMonoNerd" || return 1
    tar -xJf "$1/font.tar.xz" -C "$DATA_DIR/fonts/JetBrainsMonoNerd" || return 1
    if command -v fc-cache >/dev/null 2>&1; then
        fc-cache -f "$DATA_DIR/fonts" >/dev/null 2>&1 || true
    fi
}

install_font() {
    if command -v fc-list >/dev/null 2>&1 && fc-list | grep -q "$FONT_NAME"; then
        return 0
    fi
    echo "Downloading $FONT_NAME..."
    dir="$(mktemp -d)"
    fetch_font "$dir" || echo "Font not installed: download or checksum failed." >&2
    rm -rf -- "$dir"
}

prompt_target() {
    case "$(basename "${SHELL:-}")" in
        zsh)
            PROMPT_RC="$HOME/.zshrc"
            PROMPT_LINE='eval "$(dimaster prompt init zsh)"'
            ;;
        bash)
            PROMPT_RC="$HOME/.bashrc"
            PROMPT_LINE='eval "$(dimaster prompt init bash)"'
            ;;
        fish)
            PROMPT_RC="${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish"
            PROMPT_LINE='dimaster prompt init fish | source'
            ;;
        *)
            PROMPT_RC=""
            PROMPT_LINE=""
            ;;
    esac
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

# Настройки по умолчанию сразу, не дожидаясь первого окна; свои не трогаются.
create_config() {
    config="${XDG_CONFIG_HOME:-$HOME/.config}/dimaster/init.lua"
    [ ! -e "$config" ] || return 0
    # при `curl | sh` на входе сам скрипт: ответы мастера читаются из терминала.
    # Без терминала мастер, которому есть что спросить, ничего не запишет
    # и повторит вопрос при первом открытии окна
    answers=/dev/null
    if (: </dev/tty) 2>/dev/null; then
        answers=/dev/tty
    fi
    "$BIN_DIR/dimaster" --setup <"$answers" ||
        echo "Settings will be created on first launch." >&2
}

choose_build_profile() {
    if [ -n "${DIMASTER_PROFILE:-}" ]; then
        BUILD_PROFILE="$DIMASTER_PROFILE"
        return 0
    fi
    BUILD_PROFILE="release-fast"
    if ! (: </dev/tty) 2>/dev/null; then
        return 0
    fi
    {
        echo ""
        echo "Выберите профиль сборки:"
        echo "  1) release-fast - [beta fast] Быстрая оптимизированная сборка (thin LTO, ~40–60 с, файл на ~5% больше)"
        echo "  2) release      - [optimized] Максимальная оптимизация (fat LTO, codegen-units=1, ~2–4 мин, минимальный размер)"
        echo "  3) dev          - [beta/debug] Самая быстрая сборка без оптимизаций с debug-символами (для разработки)"
        printf "Номер профиля [1]: "
    } >/dev/tty
    IFS= read -r choice </dev/tty || return 0
    case "$choice" in
        ""|1|release-fast) BUILD_PROFILE="release-fast" ;;
        2|release) BUILD_PROFILE="release" ;;
        3|dev|debug) BUILD_PROFILE="dev" ;;
        *)
            echo "Неизвестный выбор '$choice', использую release-fast." >/dev/tty
            BUILD_PROFILE="release-fast"
            ;;
    esac
}

install_from_source() {
    src_dir="$1"
    cd -- "$src_dir"
    choose_build_profile
    case "$BUILD_PROFILE" in
        dev|debug)
            echo "Building profile: dev (target/debug)..."
            cargo build -p dimaster
            bin_path="target/debug/dimaster"
            ;;
        release)
            echo "Building profile: release (fat LTO)..."
            cargo build --release -p dimaster
            bin_path="target/release/dimaster"
            ;;
        *)
            echo "Building profile: $BUILD_PROFILE..."
            cargo build --profile "$BUILD_PROFILE" -p dimaster
            bin_path="target/$BUILD_PROFILE/dimaster"
            ;;
    esac
    mkdir -p -- "$BIN_DIR" "$ICON_DIR"
    install -m 755 "$bin_path" "$BIN_DIR/dimaster"
    install -m 644 assets/dimaster.svg "$ICON_DIR/dimaster.svg"
    mkdir -p -- "$PNG_DIR"
    install -m 644 assets/dimaster.png "$PNG_DIR/dimaster.png"
    if command -v tic >/dev/null 2>&1 && [ -f assets/dimaster.terminfo ]; then
        tic -x assets/dimaster.terminfo 2>/dev/null || true
    fi
}

install_from_release() {
    arch="$(uname -m)"
    case "$arch" in
        x86_64|amd64) target="linux-x86_64" ;;
        aarch64|arm64) target="linux-aarch64" ;;
        *)
            echo "Unsupported architecture for prebuilt binary: $arch (build from source with cargo)" >&2
            exit 1
            ;;
    esac
    choose_build_profile
    case "$BUILD_PROFILE" in
        release-fast) pkg_name="dimaster-$target-release-fast" ;;
        dev|debug) pkg_name="dimaster-$target-dev" ;;
        *) pkg_name="dimaster-$target" ;;
    esac
    tmp="$(mktemp -d)"
    trap 'rm -rf -- "$tmp"' EXIT
    base="https://github.com/$REPO/releases/latest/download"
    archive="$pkg_name.tar.gz"
    echo "Downloading DimaSter ($pkg_name) from GitHub Releases..."
    if ! curl -fsSL "$base/$archive" -o "$tmp/$archive"; then
        if [ "$pkg_name" != "dimaster-$target" ]; then
            echo "Profile archive not found in latest release, falling back to optimized release." >&2
            pkg_name="dimaster-$target"
            archive="$pkg_name.tar.gz"
            curl -fsSL "$base/$archive" -o "$tmp/$archive"
        else
            exit 1
        fi
    fi
    if curl -fsSL "$base/SHA256SUMS" -o "$tmp/SHA256SUMS" 2>/dev/null; then
        (cd "$tmp" && sha256sum -c --ignore-missing SHA256SUMS)
    fi
    tar -xzf "$tmp/$archive" -C "$tmp"
    pkg="$tmp/$pkg_name"
    mkdir -p -- "$BIN_DIR" "$ICON_DIR"
    install -m 755 "$pkg/dimaster" "$BIN_DIR/dimaster"
    if [ -f "$pkg/dimaster.svg" ]; then
        install -m 644 "$pkg/dimaster.svg" "$ICON_DIR/dimaster.svg"
    fi
    if [ -f "$pkg/dimaster.png" ]; then
        mkdir -p -- "$PNG_DIR"
        install -m 644 "$pkg/dimaster.png" "$PNG_DIR/dimaster.png"
    fi
    if command -v tic >/dev/null 2>&1 && [ -f "$pkg/dimaster.terminfo" ]; then
        tic -x "$pkg/dimaster.terminfo" 2>/dev/null || true
    fi
}

case "${1:-}" in
    --uninstall)
        uninstall
        exit 0
        ;;
    --binary)
        install_from_release
        ;;
    *)
        script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" 2>/dev/null && pwd || pwd)"
        if [ -f "$script_dir/Cargo.toml" ] && command -v cargo >/dev/null 2>&1; then
            install_from_source "$script_dir"
        else
            install_from_release
        fi
        ;;
esac

write_desktop
refresh_caches
echo "Installed: $BIN_DIR/dimaster"
install_extras
create_config
case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *) echo "Add $BIN_DIR to your PATH to run 'dimaster' directly." ;;
esac

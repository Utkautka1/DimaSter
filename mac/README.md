<p align="center">
  <img src="assets/dimaster.svg" alt="DimaSter" width="160">
</p>

<h1 align="center">DimaSter</h1>

<p align="center">
  Fast, native, low-memory terminal emulator for Linux, comfortable out of the box.<br>
  Everything is configurable in <code>Lua</code>.
</p>

<p align="center">
  <a href="#features">About</a> ·
  <a href="https://github.com/Utkautka1/DimaSter/releases/latest">Download</a> ·
  <a href="docs/lua/README.md">Documentation</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="#development--tests">Developing</a>
</p>

<p align="center">
  <b>English</b> · <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <a href="https://github.com/Utkautka1/DimaSter/actions/workflows/ci.yml"><img src="https://github.com/Utkautka1/DimaSter/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT"></a>
</p>

A Linux terminal emulator written in Rust. Configured in **Lua 5.4**, with **Kitty keyboard and graphics protocols**, **color emoji**, **shell integration**, **vi mode**, a **command palette** and a **status bar**. No shell plugins needed.

<sub>The demo animation and the screenshots use the default CPU renderer.</sub>

![DimaSter in 20 seconds: typo advice, history by prefix with Up, Tab completion menu, abbreviation, suggestion and command palette](assets/screenshots/demo.gif)

![DimaSter: fetch, file listing and highlighted code in the Glass look](assets/screenshots/main.webp)

| `dimaster docker` | `dimaster view services.csv` |
|---|---|
| ![Container screen with states, CPU and memory](assets/screenshots/docker.webp) | ![Table viewer with colored columns defined in view.lua](assets/screenshots/view.webp) |

## Features

- **Two renderers**, chosen in Lua: CPU (default, direct Wayland `wl_shm` / X11 `libX11` output without `wgpu` or `softbuffer`) and optional GPU (`--features gpu`, `wgpu`: Vulkan with OpenGL fallback). Custom Lua renderers (`renderers/*.lua`) can replace the CPU frame loop, with instant reset via `Super+Shift+P`. See [Renderers](#renderers) and [docs/lua/settings/renderer.md](docs/lua/settings/renderer.md).
- **Custom Font Rasterizer & Shaping**: `rustybuzz` text shaping with ligatures, OpenType `features`, per-style font families (`bold`, `italic`, `bold_italic`), Nerd Font icon fitting, RTL (bidi), CJK, IME preedit, and **CBDT + COLR v0/v1 color emoji**.
- **Full Keyboard & Input Support**:
  - Complete **Kitty Keyboard Protocol** (all 5 flags: disambiguate, event types, alternate keys, all keys, associated text).
  - **Unsafe Paste Protection**: warns before pasting multi-line text without bracketed paste or dangerous control sequences.
  - **Mouse Selection**: word/line/block (`Alt+drag`), auto-scroll when dragging past viewport edges, primary/clipboard `copy_on_select`, and OSC 8 hyperlinks (`Ctrl+click`).
- **Graphics Protocols**:
  - **Kitty** (`t=d/f/t/s` including POSIX shared memory, `a=f`/`a=a` frame animations, `U=1` Unicode placeholders for `tmux` + `yazi`, `x/y/w/h` cropping).
  - **Sixel**, **iTerm2** (`OSC 1337`), and built-in `dimaster icat` (images and video via `ffmpeg`) + `dimaster fetch`.
- **Memory-Efficient Scrollback**: RLE + style-run packed history compression with full reflow on resize.
- **Layered Lua 5.4 Configuration**: hot-reloaded on save, with Catppuccin Mocha and Starship defaults and built-in migration wizard from Ghostty, Kitty, and Alacritty (`dimaster --setup`) + Ghostty theme support.
- **Out-of-the-Box Smart Shell (No ZSH Plugins Needed)**: works across `zsh`, `bash`, `fish`, and `sh`:
  - **Command Syntax Highlighting**: validates commands live against `$PATH`, built-ins, and disk paths (green/red) plus flags, strings, variables, operators, and comments.
  - **Typo Correction & Ghost Autosuggestions**: suggests corrections (`cs` → `cd`, press `Ctrl+Right` / `Ctrl+End` to fix) and finishes commands from persistent history (`Right` / `End` for full line, `Ctrl+Right` word-by-word).
  - **Auto-Pairing & Colored Tools**: auto-closes `() [] {} "" ''` (`smart.autopair`), injects Catppuccin `LS_COLORS` with colored `ls`/`eza` (`smart.color_ls`), and runs `dimaster fetch` on shell startup (`smart.startup_fetch`).
  - **Fuzzy File & Directory Pickers**: built-in `fzf`-style file inserter (`Ctrl+Shift+T`) and `zoxide`-style frequent directory jumper (`Ctrl+Shift+G`), plus fuzzy-searchable command history (`Ctrl+Shift+H`).
- **Native replacements for shell plugins**: `Tab` completion menu (commands, flags, files), `↑` history search by prefix, abbreviations and cross-shell aliases from Lua ([details](docs/lua/settings/native.md)).
- **Productivity Modes & Widgets**:
  - Full Command Palette (`Ctrl+Shift+P`, `Super+Shift+P`; both are rebindable in Change keybindings), Scrollback Search (`Ctrl+Shift+F`), Vi Mode (`Ctrl+Shift+Space`), Link Hints (`Ctrl+Shift+U`), Command History (`Ctrl+Shift+H`, `Ctrl+Y` copies output), File Picker (`Ctrl+Shift+T`), Directory Jumper (`Ctrl+Shift+G`), Minimap (`Ctrl+Shift+M`), Resource Monitor (`Ctrl+Shift+O`), Status Bar (`Ctrl+Shift+B`), Sudo Fix (`Ctrl+Shift+S`), Presentation Mode (`Ctrl+Shift+Z`).
  - Lua plugin API (`~/.config/dimaster/plugins/*.lua`) and CLI remote control (`dimaster ctl`).

## Renderers

```lua
-- ~/.config/dimaster/settings/renderer.lua (or local.lua)
return {
  renderer = {
    active = "cpu", -- "cpu", "gpu" (with --features gpu), or "lua:<name>"
    custom_renderer = nil,
  },
}
```

| | `"cpu"` (default) | `"gpu"` (`--features gpu`) |
|---|---|---|
| Memory (release binary, one 788x898 window; RSS / PSS) | 34.0 / 24.0 MB idle; 36.2 / 26.3 MB peak after 250,000 output lines | not measured in this run |
| Throughput (25 MiB truecolor ANSI, real window) | **0.228 s / 109.8 MiB/s** | **0.233 s / 107.1 MiB/s** |
| Vulkan / OpenGL driver | not loaded | loaded |
| `window.opacity` | works (X11 needs a compositor) | works (X11 needs a compositor) |
| Custom Lua renderers (`renderers/*.lua`) | supported, instant reset via `Super+Shift+P` | — |
| Large screens and fast scrolling | incremental damage + scroll copy | fastest + WGSL shaders |

Details (in Russian): [renderer settings & Lua renderer API](docs/lua/settings/renderer.md).

CPU memory was sampled from `/proc/<pid>/smaps_rollup` on one AMD laptop: 100 idle samples over 10 seconds, then 25 ms sampling during a 250,000-line output workload. GPU memory was not remeasured for this release, so no current CPU/GPU memory comparison is claimed.

The CPU renderer uses an in-tree rasterizer and presents frames through native Wayland/X11 APIs. It does not link the CPU path to `wgpu`, `naga`, `softbuffer`, `wayland-client`, or `winit`; the application still uses system libraries for windowing, fonts, accessibility, and input. `--features gpu` adds the optional `wgpu` renderer. Full-surface CPU work scales with the damaged pixel area, so 4K resize and full-screen scrolling need separate measurements. Renderer settings and custom CPU renderers are documented in the guide above. The release changelog records raster benchmark samples and their limits.

## Installation

### One-Command Install (Linux x86_64 and aarch64, no Rust required)

```sh
curl -fsSL https://raw.githubusercontent.com/Utkautka1/DimaSter/main/install.sh | sh
```

This downloads the latest release binary to `~/.local/bin/dimaster`, installs the desktop entry and icon, registers `xterm-dimaster` terminfo if `tic` is available, and creates the default settings in `~/.config/dimaster` (existing ones are left alone). If missing, JetBrainsMono Nerd Font and [starship](https://starship.rs) are installed from their official releases with checksum verification; your shell files are not edited, so add `eval "$(starship init zsh)"` (or the line for your shell) to use its prompt. Set `DIMASTER_NO_EXTRAS=1` for the `sh` process to skip them. Distribution packages create the settings on first launch and do not install these extras.

To uninstall:

```sh
./install.sh --uninstall
```

### Build from Source

Dependencies: Rust toolchain, `fontconfig`, `libxkbcommon`, `libwayland-client` / `libX11` development headers; Vulkan loader or Mesa OpenGL only for optional `--features gpu`; optionally `ffmpeg` for video/WebP/JPEG in `icat`.

```sh
git clone https://github.com/Utkautka1/DimaSter.git
cd DimaSter
./install.sh
```

Or run directly with Cargo:

```sh
cargo run --release -p dimaster                # default CPU renderer (no wgpu/winit)
cargo run --release -p dimaster --features gpu # optional GPU renderer (wgpu)
DIMASTER_BACKEND=x11 cargo run --release -p dimaster
```

### macOS

The macOS port lives under `mac/` and uses AppKit (`objc2`), `CGContext`/`CALayer` (default CPU path) or `wgpu`/Metal (`--features gpu`), `sysctl`/`libproc` for process stats, and `.app`/`.dmg` packaging scripts in `packaging/macos/`:

```sh
cargo build --release -p dimaster
sh packaging/macos/build-app.sh 2.2.0 target/release/dimaster target/macos
sh packaging/macos/build-dmg.sh 2.2.0 "$(uname -m)" target/macos/DimaSter.app target/macos
```

A Homebrew Cask template is available at [packaging/macos/dimaster.rb](packaging/macos/dimaster.rb). Full architecture, CI, packaging, and `macos.*` Lua settings guide (in Russian): [docs/macos.md](docs/macos.md).

### Packaging (Arch / CachyOS, Debian / Ubuntu, Fedora / openSUSE)

Prebuilt packages for every major Linux distribution are published on [GitHub Releases](https://github.com/Utkautka1/DimaSter/releases):

- **Arch Linux / CachyOS (`pacman`)**:
  ```sh
  # Direct pacman install from Release:
  curl -LO https://github.com/Utkautka1/DimaSter/releases/latest/download/dimaster-2.2.0-1-x86_64.pkg.tar.zst
  sudo pacman -U dimaster-2.2.0-1-x86_64.pkg.tar.zst
  ```
  Or build locally via AUR-ready `PKGBUILD` ([packaging/aur/PKGBUILD](packaging/aur/PKGBUILD) or prebuilt [packaging/aur/dimaster-bin/PKGBUILD](packaging/aur/dimaster-bin/PKGBUILD)):
  ```sh
  cd packaging/aur && makepkg -si
  ```
- **Debian / Ubuntu / Linux Mint (`.deb`)**:
  ```sh
  curl -LO https://github.com/Utkautka1/DimaSter/releases/latest/download/dimaster_2.2.0_amd64.deb
  sudo apt install ./dimaster_2.2.0_amd64.deb
  ```
  Or build locally: `./packaging/deb/build-deb.sh`
- **Fedora / RHEL / openSUSE (`.rpm`)**:
  ```sh
  curl -LO https://github.com/Utkautka1/DimaSter/releases/latest/download/dimaster-2.2.0-1.x86_64.rpm
  sudo dnf install ./dimaster-2.2.0-1.x86_64.rpm
  ```
  Or build locally: `./packaging/rpm/build-rpm.sh`

Other ways:

- **Any distribution (AppImage)**: download `DimaSter-<version>-<arch>.AppImage` from Releases, then
  ```sh
  chmod +x DimaSter-*.AppImage && ./DimaSter-*.AppImage
  ```
- **aarch64**: `tar.gz`, `deb`, `rpm` and AppImage are published for ARM as well.
- **NixOS / Nix** (flake, not yet verified by the maintainer):
  ```sh
  nix run github:Utkautka1/DimaSter
  ```
- **Flatpak** (experimental, not on Flathub, not yet verified): the shell runs on the host through `flatpak-spawn`, so shell integration is not injected.
  ```sh
  flatpak-builder --user --install --force-clean build-flatpak packaging/flatpak/io.github.Utkautka1.DimaSter.yml
  ```

- **Docker** (x86_64): the window uses the host display; the shell runs *inside the container*, so your host programs are not visible there.
  ```sh
  docker pull ghcr.io/utkautka1/dimaster:latest
  ./packaging/docker/run.sh
  ```
  Without a display the image can still run commands: `docker run --rm ghcr.io/utkautka1/dimaster --headless ls`. Settings and history are kept in `~/.local/share/dimaster-docker`. Build locally: `docker build -f dimaster.dockerfile -t dimaster .` and `DIMASTER_IMAGE=dimaster ./packaging/docker/run.sh`.

## Skins

Press `Ctrl+Shift+K` to browse 800+ built-in color schemes and 8 complete looks with live preview. No config editing.

A look changes more than colors: the status bar and its contents, widgets, window frame, cursor, panels, starship prompt and a procedurally drawn background.

![All eight built-in looks: Glass, Neon, Minimal, Retro, Mac, Sunset, Night city, Petals](assets/screenshots/styles.webp)

Your own pictures become looks too: drop them into `~/.local/share/dimaster/backgrounds/` and the colors are taken from the image.

22 wallpaper looks come built in (`Ctrl+Shift+K`); they are not covered by the MIT license, see [assets/backgrounds](assets/backgrounds/README.md).

![All 22 built-in wallpaper looks](assets/screenshots/backgrounds.jpg)

<sub>The wallpapers are not covered by the MIT license; rights belong to their authors.</sub>

| Skin gallery (`Ctrl+Shift+K`) | Command palette (`Ctrl+Shift+P`) |
|---|---|
| ![Skin gallery with color swatches](assets/screenshots/skins.webp) | ![Command palette](assets/screenshots/palette.webp) |

In the gallery: `↑`/`↓` or wheel picks a color scheme, `←`/`→` switches the look, typing searches, click or `Enter` keeps the choice, `Esc` reverts. "As configured" brings your own settings back. Details: [docs/lua/themes/skins.md](docs/lua/themes/skins.md).

## Window Bar

Tiling compositors (Hyprland, niri, Sway, i3 and others) get no title bar; everywhere else DimaSter draws its own: drag it to move the window, drag the edges to resize. Every look has its own SVG icons and styling.

![Window bar in the eight looks](assets/screenshots/titlebars.webp)

```lua
-- ~/.config/dimaster/local.lua
return {
  window = { decorations = "auto" },   -- "own", "system", "none"
  ui = { title = { align = "center", icons = { size = 16, line = 2 } } },
}
```

Details (in Russian): [window](docs/lua/settings/window.md), [window buttons](docs/lua/interface/ui.md).

## Command Palette

`Ctrl+Shift+P`: commands are grouped in sections with descriptions, icons and keys. Sections, titles, descriptions and icons are configurable in Lua; anything can be hidden.

![Command palette with sections](assets/screenshots/palette-sections.webp)

Details (in Russian): [palette](docs/lua/settings/palette.md).

## Settings from the Palette

The palette (`Ctrl+Shift+P`) has a Settings section: **Edit config** lists every `.lua` file with a description and opens the chosen one in an editor in the same session (`nano` by default); **Change keybindings** rebinds keys without leaving the terminal. A saved `.lua`, plugins included, is applied at once and a notice reports the result or the error. A file is copied to `backups/edits/` before it is edited.

| Edit config | Change keybindings |
|---|---|
| ![Settings files with descriptions](assets/screenshots/settings-configs.webp) | ![Waiting for the new shortcut](assets/screenshots/settings-rebind.webp) |

Details (in Russian): [editing](docs/lua/settings/editing.md).

## Safety and Order

- **Dangerous paste and typing.** `rm -r`, `dd` to a device, `mkfs`, `curl | sh`, a fork bomb, `DROP TABLE`, `git push --force` and similar are neither pasted nor run on `Enter` without a confirmation: strict rules need `y`, soft ones also accept `Enter`; there are exceptions. Rules and texts are in Lua: [paste_guard](docs/lua/settings/guard.md).
- **Errors are visible.** A failed command and its output get a red bar on the left; `Ctrl+Shift+L` explains the exit code.
- **State reset.** `Ctrl+Shift+Backspace` restores colors, cursor, mouse and the keyboard protocol after a program that did not clean up; at every prompt this happens on its own.
- **Output in the viewer.** `Ctrl+Shift+Y` opens JSON, CSV, TSV, markdown and psql tables, tables with a delimiter, spaces or fixed width (`docker ps`, `df -h`) in `dimaster view`; any other text opens line by line.

| Dangerous paste confirmation | Error bar and exit code explanation |
|---|---|
| ![rm -rf paste confirmation](assets/screenshots/paste-guard.webp) | ![Red bar next to a failed command](assets/screenshots/error-block.webp) |

| State reset | Output in the viewer |
|---|---|
| ![Before and after a state reset](assets/screenshots/reset-state.webp) | ![A table from the output in dimaster view](assets/screenshots/view-output.webp) |

Details (in Russian): [reset and errors](docs/lua/settings/behavior.md), [output in the viewer](docs/lua/settings/view_output.md).

## Project Commands

`Ctrl+Shift+R` builds the list from project files: Makefile, justfile, Taskfile, `package.json` (manager by lock file), Cargo (workspace, binaries, examples), Go (`cmd/*`), `pyproject.toml`, Compose per service and markers for 28 languages: Python, JS/TS, C, C++, Java, C#, Go, SQL, Docker, Rust, Kotlin, Swift, PHP, Ruby, Dart, R, Scala, Lua, Shell, MATLAB, Julia, Zig, Objective-C, Perl, Haskell, Solidity, Assembly and Fortran. Commands of programs that are not installed are hidden.

![Project commands: a Cargo workspace](assets/screenshots/project-commands.webp)

Details (in Russian): [project](docs/lua/settings/project.md).

## Process Monitor

`Ctrl+Alt+M`, the `mon` command or `dimaster top`: CPU cores, memory, network, disks and a process table with tree, search, signals, priority and details (ports, open files). Keys, columns, labels, sizes and colors are configurable in Lua. Linux only.

![Process monitor](assets/screenshots/monitor.webp)

Details (in Russian): [monitor](docs/lua/settings/monitor.md).

## Usage

```sh
dimaster                       # open terminal with $SHELL
dimaster -e htop               # run a specific command
dimaster --headless ls -la     # render offscreen and print text
dimaster --setup               # run first-time config & import wizard
dimaster icat image.png        # display image/GIF/video in terminal
dimaster fetch                 # built-in system info (customizable via fetch.lua)
dimaster view a.csv b.json     # CSV, JSON, Parquet, Arrow, Excel, SQLite…: SQL, fuzzy search, plots, view.lua (docs/lua/view.md)
dimaster docker                # containers, compose, images, volumes, networks; local and SSH (docs/lua/docker.md)
dimaster top                   # process monitor
dimaster ctl info              # query or control a running window
dimaster ssh-terminfo u@host   # install xterm-dimaster terminfo on a remote server
```

## Built-in Commands

Available in the shell inside a DimaSter window, no extra programs needed. Names you already use are left alone.

| Command | What it does |
|---|---|
| `j part` | jump to a frequent directory |
| `del`, `unpack`, `pack` | trash and archives |
| `disks`, `usage`, `processes` | disk space and processes |
| `l`, `show`, `changes` | list, read and compare files |
| `ff`, `search`, `tree` | find files, search text, directory tree |
| `mon` | process monitor (`Ctrl+Alt+M`) |
| `examples` | command examples |
| `Ctrl+Shift+R` | project commands |

| `l`, `tree` | `show` |
|---|---|
| ![Directory listing with icons and a tree](assets/screenshots/files.webp) | ![Highlighted code and rendered Markdown](assets/screenshots/show.webp) |

| `changes`, `search` | `disks`, `examples`, `usage` |
|---|---|
| ![Diff with line numbers and a text search](assets/screenshots/changes.webp) | ![Disk space, tar examples and directory sizes](assets/screenshots/tools.webp) |

![Project commands menu on Ctrl+Shift+R](assets/screenshots/project.webp)

Every name, colour and symbol is configurable in Lua. Guide (Russian): [docs/commands.md](docs/commands.md).

## Keybindings & Modes

All defaults; every one can be rebound in Lua ([docs/lua/settings/keys.md](docs/lua/settings/keys.md)).

### Windows, panels and tools

| Shortcut | Action |
|---|---|
| `Ctrl+Shift+N` | New window in the same directory |
| `Ctrl+Enter` | Toggle fullscreen |
| `Ctrl+Shift+P` | Command palette |
| `Super+Shift+P` | Full command and settings palette; rebind it in Change keybindings |
| `Ctrl+Shift+K` | Skin gallery |
| `Ctrl+Shift+E` | SSH hosts from `~/.ssh/config` |
| `Ctrl+Shift+I` | Snippets |
| `Ctrl+Shift+D` | Docker containers (`Ctrl+L` logs, `Ctrl+S` start/stop, `Ctrl+R` restart) |
| `Ctrl+Alt+D` / `M` | Docker screen / process monitor in a new window |
| `Ctrl+Shift+Y` / `L` | Output in the viewer / explain the last error code |
| `Ctrl+Shift+Backspace` | Reset the terminal state (colors, cursor, mouse) |
| `Ctrl+Shift+T` | Fuzzy file picker |
| `Ctrl+Shift+G` | Jump to a frequent directory |
| `Ctrl+Shift+H` | Searchable command history (`Ctrl+Y` copies output) |
| `Ctrl+Shift+M` / `O` / `B` | Minimap / Resource monitor / Status bar |
| `Ctrl+Shift+Z` | Presentation mode |
| `Ctrl+Shift+,` | Reload configuration |

### Text, scrollback and search

| Shortcut | Action |
|---|---|
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | Copy / Paste |
| `Shift+Insert`, middle click | Paste primary selection |
| `Ctrl+Shift+X` | Copy the output of the last command |
| Drag / `Alt` + drag | Select / Block selection |
| `Shift` + mouse | Bypass program mouse capture |
| `Ctrl+Click` | Open a link or a folder |
| `Ctrl+Shift+U` | Link hints |
| `Ctrl+Shift+F` | Search scrollback (`Ctrl+R` toggles regex) |
| `Ctrl+Shift+Space` | Vi mode: motions, counts, `f t`, `yy`, `/ n N` ([all keys](docs/lua/settings/vim.md)) |
| `Shift+PageUp` / `PageDown`, wheel | Scroll by page / lines |
| `Shift+Home` / `Shift+End` | Top / bottom of scrollback |
| `Ctrl+Shift+Up` / `Down` | Previous / next prompt |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Font size: bigger / smaller / reset |

### Shell helpers

| Shortcut | Action |
|---|---|
| `Right` / `End` | Accept the autosuggestion |
| `Ctrl+Right` | Accept the next word, or fix a mistyped command |
| `Tab` | Completion menu: commands, flags, files |
| `Up` / `Down` | History commands starting with what you typed |
| `Ctrl+Shift+S` | Add `sudo` |
| `Ctrl+Shift+R` | Project commands (`justfile`, `Makefile`, `package.json`, `Cargo.toml`) |

## Configuration

DimaSter stores modular Lua 5.4 configs under `~/.config/dimaster/` (hot-reloaded automatically):

```text
~/.config/dimaster/
├── init.lua              entry point
├── lib/                  layers.lua, merge.lua
├── settings/             appearance, font, window, effects, behavior, keys
├── themes/               custom and imported themes
├── plugins/*.lua         user Lua plugins
├── profiles/             desktop/<de>.lua, session/<wayland|x11>.lua, ssh.lua, presentation.lua
├── hosts/<hostname>.lua  per-machine overrides
└── local.lua             personal overrides (applied last, untouched by --setup)
```

Layers merge top-to-bottom: `settings` -> `profiles` -> `hosts` -> `local`.
Full Lua reference: [docs/lua/README.md](docs/lua/README.md).

## Development & Tests

```sh
cargo test --workspace
cargo check -p dimaster --features gpu
cargo clippy --workspace --all-targets -- -D warnings
cargo bench -p dimaster-render --bench raster
cargo bench -p dimaster-grid
```

## Architecture

| Crate | Responsibility |
|---|---|
| `dimaster-vt` | Streaming VT/ANSI escape sequence parser |
| `dimaster-grid` | Terminal state, screen, compressed scrollback, reflow, graphics state |
| `dimaster-pty` | PTY spawning and process management |
| `dimaster-font` | Font discovery, `rustybuzz` shaping, outline & COLR/CBDT rasterizer |
| `dimaster-render` | Custom CPU rasterizer (`wl_shm` / `libX11`), glyph atlas, bidi, Lua renderer API, optional `wgpu` (`--features gpu`) |
| `dimaster-image` | PNG, GIF, and Sixel decoders (+ `ffmpeg` fallback) |
| `dimaster-config` | Lua 5.4 config loader (`settings/renderer.lua`, `settings/render_*.lua`, `renderers/*.lua`), importer, plugins |
| `dimaster-limits` | Safety limits and internal values, adjustable from Lua (`limits`) |
| `dimaster-data` | Tabular formats for `view` |
| `dimaster-view` | The `dimaster view` screen |
| `dimaster-docker` | The `dimaster docker` screen |
| `dimaster-top` | Process monitor |
| `dimaster-access` | Screen reader support (AT-SPI) |
| `dimaster-i18n` | Built-in localization (`en`, `ru`, extensible via Lua) |
| `dimaster` | Native Wayland (`xdg-shell`) / X11 (`libX11`) window & `libxkbcommon` input, SVG icon rasterizer, modes, CLI |

Architecture diagrams: [docs/UML.md](docs/UML.md).

## License

[MIT](LICENSE)

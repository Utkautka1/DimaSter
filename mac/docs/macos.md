# DimaSter на macOS

Отдельный порт терминала для macOS располагается в каталоге `mac/` и сохраняет полную совместимость с конфигурацией Lua 5.4, темами, плагинами и встроенными утилитами (`dimaster view`, `dimaster docker`, `dimaster top`, `dimaster prompt`, `dimaster history`, `dimaster icat`, `dimaster fetch`).

## Архитектура порта

| Подсистема | Linux | macOS (`mac/`) |
|---|---|---|
| Окно, события, меню | Wayland (`wl_shm`) / X11 (`libX11`) + `libxkbcommon` | AppKit через `objc2` (`NSApplication`, `NSWindow`, `NSView`, `NSMenu`) |
| CPU-рендер (по умолчанию) | Прямой вывод в `wl_shm` / `XPutImage` | `CGContext` / `CALayer` (поддержка HiDPI / Retina `backingScaleFactor`) |
| GPU-рендер (`--features gpu`) | `wgpu` (Vulkan / OpenGL) | `wgpu` с бэкендом **Metal** |
| Монитор процессов (`dimaster top`) | `/proc` | `sysctl` / `libproc` |
| Поиск и рендеринг шрифтов | `fontconfig` + `fontdb` + `rustybuzz` | CoreText / системные каталоги macOS + `fontdb` + `rustybuzz` |
| Интеграция со средой | `.desktop`, `xdg-open`, `notify-send` | `DimaSter.app`, `open`, нативные уведомления macOS, буфер обмена через `NSPasteboard` |

### Основные особенности реализации

- **AppKit и Retina**: масштаб экрана берётся из `NSWindow.backingScaleFactor`, события клавиатуры и модификаторов переводятся с учётом `Option`, `Command`, раскладок и Kitty Keyboard Protocol.
- **Графика**: CPU-путь не требует GPU-драйвера и выводит готовый буфер пикселей через `CGContext`/`CALayer`. При сборке с `--features gpu` задействуется `wgpu` поверх Metal, включая WGSL-шейдеры `window.shader` и `window.shader_bg`.
- **Терминал и PTY**: `dimaster-pty` работает через стандартные POSIX PTY, `dimaster.terminfo` устанавливается в `~/.terminfo` и копируется в `DimaSter.app/Contents/Resources/`.
- **Конфигурация**: `~/.config/dimaster/` (те же слои `settings -> profiles -> hosts -> local`).

## Сборка локально

Требования:

- macOS 11 (Big Sur) или новее (Apple Silicon `aarch64` или Intel `x86_64`);
- Xcode Command Line Tools (`xcode-select --install`);
- Rust toolchain (`rustup`).

```sh
cd mac

# Проверка форматирования, линтера и тестов
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast

# Сборка и запуск CPU-рендера (по умолчанию)
cargo build --release -p dimaster
cargo run --release -p dimaster

# Сборка с GPU-рендером (wgpu / Metal)
cargo build --release --features gpu -p dimaster
```

## Упаковка: `.app`, `.dmg` и Homebrew Cask

Все скрипты упаковки находятся в `mac/packaging/macos/`:

| Файл | Назначение |
|---|---|
| `Info.plist.in` | Шаблон манифеста бандла (`io.github.Utkautka1.DimaSter`, `NSHighResolutionCapable = true`, подстановка `@VERSION@`) |
| `build-app.sh` | Собирает `DimaSter.app`, генерирует `DimaSter.icns` через `sips` + `iconutil` из `assets/dimaster.png`, копирует `dimaster.terminfo` и подписывает бандл ad-hoc (`codesign --force --deep --sign -`) |
| `build-dmg.sh` | Создаёт сжатый образ `DimaSter-<version>-<arch>.dmg` (`UDZO`) с ярлыком на `/Applications` через `hdiutil` |
| `dimaster.rb` | Шаблон Homebrew Cask для установки из GitHub Releases |

### Сборка `.app` и `.dmg`

```sh
cd mac
cargo build --release -p dimaster

# Собрать DimaSter.app
sh packaging/macos/build-app.sh 2.2.0 target/release/dimaster target/macos

# Упаковать в сжатый .dmg
sh packaging/macos/build-dmg.sh 2.2.0 "$(uname -m)" target/macos/DimaSter.app target/macos
```

Установить локально собранный `dimaster.terminfo`:

```sh
tic -x -o ~/.terminfo assets/dimaster.terminfo
```

> При первом запуске ad-hoc подписанного приложения с интернета macOS Gatekeeper может запросить подтверждение (`Системные настройки → Конфиденциальность и безопасность → Всё равно открыть`) или снятие карантина: `xattr -dr com.apple.quarantine /Applications/DimaSter.app`.

### Установка через Homebrew (шаблон cask)

```sh
brew install --cask mac/packaging/macos/dimaster.rb
```

Шаблон скачивает `DimaSter-<version>-<arch>.dmg` из GitHub Releases, копирует `DimaSter.app` в `/Applications`, добавляет бинарник `dimaster` в `PATH` и при наличии `tic` регистрирует `xterm-dimaster` в `~/.terminfo`.

## CI (GitHub Actions)

Workflow описан в [`.github/workflows/macos.yml`](../../.github/workflows/macos.yml) и запускается на `macos-latest` при изменениях в `mac/**` или самом workflow, а также вручную через `workflow_dispatch`:

1. **`check`**: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast`, сборка release CPU и release GPU (`--features gpu`).
2. **`package`** (на тегах `v*` и при `workflow_dispatch`): кросс-сборка для `aarch64-apple-darwin` и `x86_64-apple-darwin`, упаковка в `.app.zip` и `.dmg`, загрузка артефактов через `actions/upload-artifact@v4`.

## Настройки Lua (`macos.*`)

Параметры macOS задаются в таблице `macos` (например, в `~/.config/dimaster/local.lua` или `~/.config/dimaster/settings/window.lua`) и игнорируются на Linux:

| Ключ | Тип и значения | По умолчанию | Описание |
|---|---|---|---|
| `macos.titlebar_style` | `"normal"`, `"transparent"`, `"hidden"` | `"normal"` | Стиль системной полосы заголовка macOS (`transparent` объединяет фон терминала с областью заголовка, `hidden` скрывает заголовок) |
| `macos.option_as_alt` | `"none"`, `"left"`, `"right"`, `"both"` | `"both"` | Обрабатывать клавишу `Option` (`⌥`) как `Alt`/`Meta` для сочетаний в shell и Vim (вместо ввода спецсимволов) |
| `macos.window_shadow` | `boolean` | `true` | Системная тень вокруг окна |
| `macos.fullscreen_mode` | `"native"`, `"simple"` | `"native"` | `"native"` — нативный Space macOS; `"simple"` — растяжение на текущий экран без переключения рабочего пространства |
| `macos.hide_when_typing` | `boolean` | `false` | Автоматически скрывать указатель мыши при наборе текста |
| `macos.secure_input` | `boolean` | `false` | Включать Secure Event Input при активном окне (защита от перехвата нажатий) |
| `macos.quit_when_last_window_closed` | `boolean` | `true` | Завершать приложение при закрытии последнего окна |
| `macos.background_blur` | `integer` (`0`–`100`) | `0` | Радиус размытия под прозрачным окном (`NSVisualEffectView`) |
| `macos.dock_badge` | `string \| nil` | `nil` | Текст бейджа на иконке в Dock |

Пример конфигурации:

```lua
-- ~/.config/dimaster/local.lua
return {
  window = {
    opacity = 0.88,
  },
  macos = {
    titlebar_style = "transparent",
    option_as_alt = "left",
    background_blur = 20,
    fullscreen_mode = "native",
    quit_when_last_window_closed = false,
  },
}
```

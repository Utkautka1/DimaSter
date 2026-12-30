<p align="center">
  <img src="assets/dimaster.svg" alt="DimaSter" width="160">
</p>

<h1 align="center">DimaSter</h1>

<p align="center">
  Быстрый нативный терминал для Linux с малым расходом памяти, удобный сразу после установки.<br>
  Всё настраивается на <code>Lua</code>.
</p>

<p align="center">
  <a href="#возможности">О проекте</a> ·
  <a href="https://github.com/Utkautka1/DimaSter/releases/latest">Скачать</a> ·
  <a href="docs/lua/README.md">Документация</a> ·
  <a href="CONTRIBUTING.ru.md">Участие</a> ·
  <a href="#разработка">Разработка</a>
</p>

<p align="center">
  <b>Русский</b> · <a href="README.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/Utkautka1/DimaSter/actions/workflows/ci.yml"><img src="https://github.com/Utkautka1/DimaSter/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT"></a>
</p>

Быстрый эмулятор терминала для Linux на Rust. Настраивается на **Lua 5.4**, поддерживает **протоколы Kitty** (клавиатура и графика), **цветные эмодзи**, интеграцию с shell, vi-режим, палитру команд и свою строку статуса. Поставил — и удобно сразу, без плагинов shell.

<sub>Анимация и снимки сделаны с рендером по умолчанию (процессором).</sub>

![DimaSter за 20 секунд: совет при опечатке, история стрелкой, меню по Tab, сокращение, подсказка и палитра команд](assets/screenshots/demo.gif)

![DimaSter: fetch, список файлов и подсветка кода в стиле Glass](assets/screenshots/main.webp)

| `dimaster docker` | `dimaster view services.csv` |
|---|---|
| ![Экран контейнеров: состояние, CPU и память](assets/screenshots/docker.webp) | ![Просмотр таблицы с цветными колонками](assets/screenshots/view.webp) |

## Возможности

- **Два рендера** на выбор в Lua: процессором (по умолчанию, прямой вывод на Wayland `wl_shm` и X11 `libX11` без `wgpu` и `softbuffer`) и опциональный GPU (`--features gpu`, `wgpu`: Vulkan, при отсутствии OpenGL). Поддерживаются пользовательские Lua-рендереры (`renderers/*.lua`) и мгновенный сброс через `Super+Shift+P`. См. [Рендер](#рендер) и [docs/lua/settings/renderer.md](docs/lua/settings/renderer.md).
- **Текст:** лигатуры (`rustybuzz`), OpenType-признаки, отдельные шрифты для начертаний, значки Nerd Font, письмо справа налево, CJK, ввод через IME, цветные эмодзи (CBDT, COLR v0/v1).
- **Ввод:** полный протокол клавиатуры Kitty; предупреждение перед опасной вставкой; выделение словами, строками и блоком (`Alt` + протяжка); ссылки OSC 8 (`Ctrl` + щелчок).
- **Картинки:** Kitty (включая анимацию и `tmux` + `yazi`), Sixel, iTerm2; `dimaster icat` показывает картинки и видео (через `ffmpeg`).
- **История прокрутки** хранится сжато и переносится по ширине при изменении окна.
- **Удобный shell без плагинов** (`zsh`, `bash`, `fish`, `sh`):
  - подсветка набираемой команды и проверка, существует ли она;
  - подсказки из истории и исправление опечаток (`cs` → `cd`);
  - автозакрытие скобок и кавычек, цветной `ls`;
  - выбор файла (`Ctrl+Shift+T`), переход в частую папку (`Ctrl+Shift+G`), поиск по истории (`Ctrl+Shift+H`).
- **Своё вместо плагинов:** меню по `Tab` (команды, флаги, файлы), поиск по истории стрелкой `↑`, сокращения и алиасы из Lua для всех shell — [подробнее](docs/lua/settings/native.md).
- **Помощь при ошибке:** нет прав — подскажет `sudo`; опечатка — похожую команду; программа не установлена — команду поиска пакета.
- **Режимы и панели:** палитра команд, поиск по истории прокрутки, vi-режим, метки на ссылках, миникарта, монитор ресурсов, строка статуса, режим презентации.
- **Расширение:** плагины на Lua (`~/.config/dimaster/plugins/*.lua`) и управление из консоли (`dimaster ctl`).

## Рендер

```lua
-- ~/.config/dimaster/settings/renderer.lua (или local.lua)
return {
  renderer = {
    active = "cpu", -- "cpu", "gpu" (в сборке с --features gpu) или "lua:<имя>"
    custom_renderer = nil,
  },
}
```

| | `"cpu"` (по умолчанию) | `"gpu"` (`--features gpu`) |
|---|---|---|
| Память (release-бинарник, одно окно 788×898; RSS / PSS) | 34,0 / 24,0 МБ в простое; пик 36,2 / 26,3 МБ после вывода 250 000 строк | в этом прогоне не измерялась |
| Пропускная способность (25 МиБ truecolor ANSI, окно) | **0,228 с / 109,8 МиБ/с** | **0,233 с / 107,1 МиБ/с** |
| Драйвер Vulkan / OpenGL | не загружается | загружается |
| `window.opacity` | действует (на X11 нужен композитор) | действует (на X11 нужен композитор) |
| Пользовательские Lua-рендереры (`renderers/*.lua`) | поддерживаются, сброс через `Super+Shift+P` | — |
| Большой экран и быстрая прокрутка | инкрементальный damage + сдвиг строк | быстрее всего + WGSL-шейдеры |

Подробнее: [настройки рендера и API пользовательского Lua-рендерера](docs/lua/settings/renderer.md).

Память CPU измерялась через `/proc/<pid>/smaps_rollup` на одном ноутбуке с AMD: 100 отсчётов в простое за 10 секунд, затем отсчёты каждые 25 мс во время вывода 250 000 строк. Память GPU для этого релиза повторно не измерялась, поэтому актуальное сравнение CPU и GPU не приводится.

CPU-рендерер использует собственную растеризацию и выводит кадр через нативные API Wayland/X11. CPU-путь не связан с `wgpu`, `naga`, `softbuffer`, `wayland-client` или `winit`; при этом приложение использует системные библиотеки для окна, шрифтов, доступности и ввода. `--features gpu` добавляет опциональный рендерер `wgpu`. Время полного обновления CPU зависит от площади повреждённых пикселей, поэтому для 4K-resize и полноэкранной прокрутки нужны отдельные замеры. Настройки и пользовательский CPU-рендерер подробно описаны в руководстве выше. В changelog приведены замеры растеризации и ограничения их интерпретации.

## Установка

### Одной командой (Linux x86_64 и aarch64, Rust не нужен)

```sh
curl -fsSL https://raw.githubusercontent.com/Utkautka1/DimaSter/main/install.sh | sh
```

Скачивает бинарник последнего релиза в `~/.local/bin/dimaster`, ставит ярлык, значок и описание терминала `xterm-dimaster` (если есть `tic`).

В конце установки `install.sh` создаёт `~/.config/dimaster` с настройками по умолчанию. Если нашлись настройки Ghostty, kitty или Alacritty, мастер предложит перенести их. Уже существующие настройки не заменяются. При установке пакетом (`deb`, `rpm`, `pacman`, AppImage) папка создаётся при первом открытии окна.

Скрипт также ставит, если их нет, шрифт **JetBrainsMono Nerd Font** (в `~/.local/share/fonts`) и [starship](https://starship.rs) (в `~/.local/bin`) из их официальных релизов с проверкой контрольной суммы. Ваши файлы shell он не меняет: чтобы включить приглашение starship, добавьте, например, в `~/.zshrc` строку `eval "$(starship init zsh)"`. Без дополнений: `curl -fsSL …/install.sh | DIMASTER_NO_EXTRAS=1 sh`. Пакеты (`deb`, `rpm` и другие) шрифт и starship не ставят.

Удалить:

```sh
./install.sh --uninstall
```

### Пакеты

Готовые пакеты лежат в [релизах](https://github.com/Utkautka1/DimaSter/releases).

| Система | Команды |
|---|---|
| Arch, CachyOS | `curl -LO https://github.com/Utkautka1/DimaSter/releases/latest/download/dimaster-2.2.0-1-x86_64.pkg.tar.zst` и `sudo pacman -U dimaster-2.2.0-1-x86_64.pkg.tar.zst` |
| Debian, Ubuntu, Mint | `curl -LO https://github.com/Utkautka1/DimaSter/releases/latest/download/dimaster_2.2.0_amd64.deb` и `sudo apt install ./dimaster_2.2.0_amd64.deb` |
| Fedora, openSUSE | `curl -LO https://github.com/Utkautka1/DimaSter/releases/latest/download/dimaster-2.2.0-1.x86_64.rpm` и `sudo dnf install ./dimaster-2.2.0-1.x86_64.rpm` |
| Любая | `DimaSter-<версия>-<архитектура>.AppImage`: `chmod +x` и запустить |

Для ARM публикуются `tar.gz`, `deb`, `rpm` и AppImage. Рецепты для Arch лежат в [packaging/aur](packaging/aur).

Экспериментально и автором не проверено:

- **Nix:** `nix run github:Utkautka1/DimaSter`
- **Flatpak** (нет на Flathub; shell запускается на хосте, интеграция не подключается): `flatpak-builder --user --install --force-clean build-flatpak packaging/flatpak/io.github.Utkautka1.DimaSter.yml`

**Docker** (x86_64): окно использует дисплей хоста, а shell работает *внутри контейнера* — программы хоста там не видны.

```sh
docker pull ghcr.io/utkautka1/dimaster:latest
./packaging/docker/run.sh
```

### Из исходников

Нужны Rust, `fontconfig`, `libxkbcommon`, заголовки `libwayland-client` и `libX11`; загрузчик Vulkan или Mesa — только для опциональной сборки `--features gpu`; `ffmpeg` — по желанию.

```sh
git clone https://github.com/Utkautka1/DimaSter.git
cd DimaSter
./install.sh
```

Или напрямую через Cargo:

```sh
cargo run --release -p dimaster                # стандартный CPU-рендерер (без wgpu и winit)
cargo run --release -p dimaster --features gpu # опциональный GPU-рендерер (wgpu)
DIMASTER_BACKEND=x11 cargo run --release -p dimaster
```

### macOS

Порт для macOS расположен в каталоге `mac/`: окно и события через AppKit (`objc2`), вывод через `CGContext`/`CALayer` (по умолчанию) или `wgpu`/Metal (`--features gpu`), мониторинг процессов через `sysctl`/`libproc`, а также скрипты упаковки `.app`/`.dmg` в `packaging/macos/`:

```sh
cargo build --release -p dimaster
sh packaging/macos/build-app.sh 2.2.0 target/release/dimaster target/macos
sh packaging/macos/build-dmg.sh 2.2.0 "$(uname -m)" target/macos/DimaSter.app target/macos
```

Шаблон Homebrew Cask лежит в [packaging/macos/dimaster.rb](packaging/macos/dimaster.rb). Подробно об архитектуре, сборке, CI и параметрах Lua `macos.*`: [docs/macos.md](docs/macos.md).

## Оформление

`Ctrl+Shift+K` открывает витрину: 800+ цветовых схем и 8 готовых стилей с живым предпросмотром. Стиль меняет не только цвета: строку статуса, виджеты, рамку окна, курсор, панели, приглашение starship и фон.

![Все восемь стилей: Glass, Neon, Minimal, Retro, Mac, Sunset, Night city, Petals](assets/screenshots/styles.webp)

Свои картинки тоже становятся стилями: положите их в `~/.local/share/dimaster/backgrounds/`, цвета возьмутся из изображения.

22 стиля с обоями есть сразу после установки (`Ctrl+Shift+K`). Лицензия MIT на картинки не распространяется: см. [assets/backgrounds](assets/backgrounds/README.md).

![Все 22 стиля с обоями](assets/screenshots/backgrounds.jpg)

<sub>Лицензия MIT на обои не распространяется; права принадлежат их авторам.</sub>

| Витрина скинов (`Ctrl+Shift+K`) | Палитра команд (`Ctrl+Shift+P`) |
|---|---|
| ![Витрина скинов](assets/screenshots/skins.webp) | ![Палитра команд](assets/screenshots/palette.webp) |

Подробнее: [скины](docs/lua/themes/skins.md).

## Полоса окна

В тайловых композиторах (Hyprland, niri, Sway, i3 и других) полосы нет, в остальных DimaSter рисует свою: за неё окно перетаскивается, за края меняется размер. У каждого стиля свои SVG-значки и оформление.

![Полоса окна в восьми стилях](assets/screenshots/titlebars.webp)

```lua
-- ~/.config/dimaster/local.lua
return {
  window = { decorations = "auto" },   -- "own", "system", "none"
  ui = { title = { align = "center", icons = { size = 16, line = 2 } } },
}
```

Подробно: [окно](docs/lua/settings/window.md) и [кнопки окна](docs/lua/interface/ui.md#кнопки-окна).

## Палитра команд

`Ctrl+Shift+P`: команды собраны в разделы с пояснениями, значками и клавишами. Разделы, названия, пояснения и значки меняются в Lua, лишнее скрывается.

![Палитра команд с разделами](assets/screenshots/palette-sections.webp)

Подробно: [палитра](docs/lua/settings/palette.md).

## Настройки из палитры

В палитре (`Ctrl+Shift+P`) раздел «Настройки»: **«Изменить конфиг»** показывает все `.lua` с пояснением к каждому и по `Enter` открывает выбранный в редакторе этой же сессии (по умолчанию `nano`); **«Изменение биндов»** меняет клавиши без выхода в конфиг. Сохранённый `.lua`, в том числе плагин, применяется сразу, плашка сообщает результат или ошибку. Перед правкой файл копируется в `backups/edits/`.

| Изменить конфиг | Изменение биндов |
|---|---|
| ![Список файлов настроек с пояснениями](assets/screenshots/settings-configs.webp) | ![Ожидание нового сочетания](assets/screenshots/settings-rebind.webp) |

Подробно: [editing](docs/lua/settings/editing.md).

## Безопасность и порядок

- **Опасная вставка и набор.** `rm -r`, `dd` на устройство, `mkfs`, `curl | sh`, форк-бомба, `DROP TABLE`, `git push --force` и другие не вставляются и не выполняются при `Enter` без подтверждения: строгие правила только `y`, мягкие ещё и `Enter`; есть исключения. Правила и тексты в Lua: [paste_guard](docs/lua/settings/guard.md).
- **Ошибки видно сразу.** У неудачной команды и её вывода красная полоса слева, `Ctrl+Shift+L` расшифровывает код выхода.
- **Сброс состояния.** `Ctrl+Shift+Backspace` возвращает цвета, курсор, мышь и клавиатурный протокол после программы, которая не прибралась; на каждом приглашении это происходит само.
- **Вывод в просмотрщике.** `Ctrl+Shift+Y` открывает JSON, CSV, TSV, markdown и psql, таблицы с разделителем, пробелами или фиксированной шириной (`docker ps`, `df -h`) в `dimaster view`; любой другой текст открывается по строкам.

| Подтверждение опасной вставки | Полоса ошибки и разбор кода |
|---|---|
| ![Подтверждение вставки rm -rf](assets/screenshots/paste-guard.webp) | ![Красная полоса у неудачной команды](assets/screenshots/error-block.webp) |

| Сброс состояния | Вывод в просмотрщике |
|---|---|
| ![До и после сброса состояния](assets/screenshots/reset-state.webp) | ![Таблица из вывода в dimaster view](assets/screenshots/view-output.webp) |

Подробно: [сброс и ошибки](docs/lua/settings/behavior.md), [вывод в просмотрщике](docs/lua/settings/view_output.md).

## Команды проекта

`Ctrl+Shift+R` собирает команды из файлов проекта: Makefile, justfile, Taskfile, `package.json` (менеджер по lock-файлу), Cargo (рабочее пространство, бинарники, примеры), Go (`cmd/*`), `pyproject.toml`, Compose по сервисам и признаки 28 языков: Python, JS/TS, C, C++, Java, C#, Go, SQL, Docker, Rust, Kotlin, Swift, PHP, Ruby, Dart, R, Scala, Lua, Shell, MATLAB, Julia, Zig, Objective-C, Perl, Haskell, Solidity, Assembly и Fortran. Команды программ, которых нет в системе, скрыты.

![Команды проекта: рабочее пространство Cargo](assets/screenshots/project-commands.webp)

Подробно: [project](docs/lua/settings/project.md).

## Монитор процессов

`Ctrl+Alt+M`, команда `mon` или `dimaster top`: ядра, память, сеть, диски и таблица процессов с деревом, поиском, сигналами, приоритетом и подробностями (порты, открытые файлы). Клавиши, колонки, надписи, размеры и цвета настраиваются в Lua. Только Linux.

![Монитор процессов на демонстрационных задачах](assets/screenshots/monitor.webp)

Подробно: [монитор](docs/lua/settings/monitor.md).

## Команды

```sh
dimaster                       # окно с вашим $SHELL
dimaster -e htop               # окно с программой
dimaster --headless ls -la     # без окна, напечатать экран
dimaster --setup               # мастер настройки и переноса
dimaster icat image.png        # картинка, GIF или видео в терминале
dimaster fetch                 # сведения о системе
dimaster view a.csv b.json     # таблицы: CSV, JSON, Parquet, Arrow, Excel, SQLite…
dimaster docker                # контейнеры локально и по SSH
dimaster top                   # монитор процессов
dimaster ctl info              # управление открытым окном
dimaster ssh-terminfo u@host   # описание терминала на сервер
```

## Встроенные команды

Работают в окне DimaSter без отдельных программ; занятые имена не перехватываются.

| Команда | Что делает |
|---|---|
| `j часть` | перейти в частую папку |
| `del`, `unpack`, `pack` | корзина и архивы |
| `disks`, `usage`, `processes` | место на дисках и процессы |
| `l`, `show`, `changes` | список, чтение и сравнение файлов |
| `ff`, `search`, `tree` | поиск и дерево папок |
| `mon` | монитор процессов (`Ctrl+Alt+M`) |
| `examples` | примеры команд |
| `Ctrl+Shift+R` | команды проекта |
| `Ctrl+Alt+M` | монитор процессов |

| `l`, `tree` | `show` |
|---|---|
| ![Список папки со значками и дерево](assets/screenshots/files.webp) | ![Подсвеченный код и оформленный Markdown](assets/screenshots/show.webp) |

| `changes`, `search` | `disks`, `examples`, `usage` |
|---|---|
| ![Diff с номерами строк и поиск по тексту](assets/screenshots/changes.webp) | ![Место на дисках, примеры tar и размеры папок](assets/screenshots/tools.webp) |

![Меню команд проекта по Ctrl+Shift+R](assets/screenshots/project.webp)

Подробно и с примерами: [docs/commands.md](docs/commands.md).

## Клавиши

Все по умолчанию; любую можно [переназначить](docs/lua/settings/keys.md).

| Сочетание | Действие |
|---|---|
| `→` / `End` | принять подсказку |
| `Ctrl+→` | следующее слово или исправить опечатку |
| `Tab` | меню дополнения: команды, флаги, файлы |
| `↑` / `↓` | история команд с тем же началом |
| `Ctrl+Shift+P` | палитра команд |
| `Super+Shift+P` | полная палитра команд и настроек; бинд можно изменить в «Изменении биндов» |
| `Ctrl+Shift+K` | скины |
| `Ctrl+Shift+H` | история команд (`Ctrl+Y` копирует вывод) |
| `Ctrl+Shift+T` / `G` | выбрать файл / перейти в папку |
| `Ctrl+Shift+S` | добавить `sudo` |
| `Ctrl+Shift+N` | новое окно в том же каталоге |
| `Ctrl+Enter` | полный экран |
| `Ctrl+Shift+C` / `V` | копировать / вставить |
| `Ctrl+Shift+X` | скопировать вывод последней команды |
| `Ctrl+Shift+F` | поиск по истории прокрутки |
| `Ctrl+Shift+Space` | vi-режим ([клавиши](docs/lua/settings/vim.md)) |
| `Ctrl+Shift+R` | команды проекта |
| `Ctrl+Shift+U` | метки на ссылках |
| `Ctrl+Shift+↑` / `↓` | предыдущее / следующее приглашение |
| `Ctrl+Shift+E` / `I` / `D` | серверы SSH / сниппеты / контейнеры |
| `Ctrl+Alt+D` / `M` | экран Docker / монитор процессов в новом окне |
| `Ctrl+Shift+Y` / `L` | вывод в просмотрщике / расшифровка кода последней ошибки |
| `Ctrl+Shift+Backspace` | сбросить состояние терминала (цвета, курсор, мышь) |
| `Ctrl+Shift+M` / `O` / `B` | миникарта / монитор / строка статуса |
| `Ctrl+Shift+Z` | презентация |
| `Ctrl+=` / `-` / `0` | размер шрифта |
| `Ctrl+Shift+,` | перечитать настройки |

## Настройка

Настройки лежат в `~/.config/dimaster` и применяются на лету.

```text
~/.config/dimaster/
├── init.lua              точка входа
├── lib/                  layers.lua, merge.lua
├── settings/             appearance, font, window, effects, behavior, keys
├── themes/               свои и перенесённые темы
├── plugins/*.lua         плагины
├── profiles/             рабочий стол, сессия, ssh, презентация
├── hosts/<машина>.lua    настройки одной машины
└── local.lua             ваши правки: читаются последними, мастер их не трогает
```

```lua
-- ~/.config/dimaster/local.lua
return {
  language = "ru",
  renderer = "cpu",
  font = { size = 12 },
  window = { opacity = 0.85 },
}
```

Три отдельные таблицы:

| Таблица | Что в ней |
|---|---|
| [`help`](docs/lua/settings/help.md) | приветствие и советы при ошибке |
| [`tuning`](docs/lua/settings/tuning.md) | тайминги, клавиши подсказок, размеры списков |
| [`limits`](docs/lua/settings/limits.md) | защитные пределы и мелкие размеры. **Менять осторожно:** увеличив предел, вы снимаете защиту |

Полный справочник: [docs/lua](docs/lua/README.md). Новичку: [с чего начать](docs/lua/start.md).

## Чего нет

Вкладок и сплитов (не планировались). Полный список отличий от Ghostty и kitty — в [справочнике](docs/lua/README.md).

## Разработка

```sh
cargo test --workspace
cargo check -p dimaster --features gpu
cargo clippy --workspace --all-targets -- -D warnings
cargo bench -p dimaster-render --bench raster
cargo bench -p dimaster-grid
```

| Крейт | Назначение |
|---|---|
| `dimaster-vt` | разбор escape-последовательностей |
| `dimaster-grid` | состояние терминала, экран, история, графика |
| `dimaster-pty` | псевдотерминал и процессы |
| `dimaster-font` | шрифты, шейпинг, растеризация |
| `dimaster-render` | собственный CPU-рендерер (`wl_shm` / `libX11`), атлас, bidi, API Lua-рендерера, опциональный `wgpu` (`--features gpu`) |
| `dimaster-image` | PNG, GIF, Sixel |
| `dimaster-config` | конфиг на Lua 5.4 (`settings/renderer.lua`, `settings/render_*.lua`, `renderers/*.lua`), импорт, плагины |
| `dimaster-limits` | защитные пределы, изменяемые из Lua |
| `dimaster-top` | монитор процессов |
| `dimaster-access` | экранные дикторы (AT-SPI) |
| `dimaster-i18n` | переводы (`en`, `ru`, свои на Lua) |
| `dimaster-data` | чтение табличных форматов для `view` |
| `dimaster-view` | экран `dimaster view` |
| `dimaster-docker` | экран `dimaster docker` |
| `dimaster` | нативное окно Wayland (`xdg-shell`) / X11 (`libX11`) и ввод (`libxkbcommon`), свои SVG-иконки, режимы, CLI |

Диаграммы архитектуры: [docs/UML.md](docs/UML.md).

## Лицензия

[MIT](LICENSE)

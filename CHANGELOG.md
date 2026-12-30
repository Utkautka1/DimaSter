# Что изменилось в DimaSter

## Unreleased

Пока нет изменений после выпуска 2.3.2.

## 2.3.2 — 30 декабря 2026

### Исправления

- **Быстрый переход по папкам (`Ctrl+Shift+G`):** `merge_dirs` в `modes/picker.rs` (`2b13d7f`) теперь отфильтровывает несуществующие каталоги, чтобы в списке не появлялись уже удалённые директории.

## 2.3.1 — 30 декабря 2026

### Новые возможности

- **Единый `guard` (`paste_guard` ↔ `dimash`):** при вставке и нажатии `Enter` терминал дополнительно вызывает `dimash guard check --json` (при наличии `dimash` в `PATH`) с мягким откатом на Lua-правила.
- **`dimaster --setup`:** при обнаружении `dimash` автоматически создаётся стартовый `~/.config/dimash/init.lua` (если файл ещё не существует) с включённой `dimash.ecosystem`.
- **CI:** в `.github/workflows/ci.yml` добавлен опциональный шаг `Mirror release to Gitea` (активируется при наличии секрета `GITEA_TOKEN` на GitHub).

### Производительность

- **`dimaster-vt` (`d59fefc`):** `Params` переведены с кучи (`Vec<u16>` + `Vec<usize>`) на стековые массивы (`[u16; 32]` + `[u8; 32]`) без аллокаций в горячем цикле CSI/DCS.
- **`dimaster-grid` (`1ce4e61`):** убран `Peekable` в `sgr::apply`, вынесен `apply_group`, добавлен `#[inline]` в `sgr.rs`, `clear_extras`, `write_ascii`, `make_room`, `move_after_print`. Criterion: `advance/ascii` **`135.7 MiB/s`**, `advance/colors` **`101.7 MiB/s`**, `advance/unicode` **`78.8 MiB/s`**.
- **Сравнение памяти пустого окна (`release`, `fat LTO`, `target-cpu=native`):** `dimaster` **`25.0 MB` RSS / `18.8 MB` PSS / `5.2 MB` Private_Dirty** — #1 среди `foot`, `alacritty`, `kitty`, `ghostty`.

### Исправления
- **CI и упаковка:**
  - В `.github/workflows/ci.yml` джобы `packages`, `docker`, `release` и `aur` пропускают macOS-пререлизные теги (`!contains(github.ref_name, '-macos')`).
  - В `packaging/rpm/build-rpm.sh` версия нормализуется (`-` → `~`), в `packaging/arch/build-pacman.sh` (`-` → `_`), чтобы `rpmbuild` и `makepkg` не падали на pre-release тегах.
  - В `mac/crates/dimaster-view/Cargo.toml` добавлена Unix-зависимость `libc.workspace = true` (исправляет `E0433` в `crates/dimaster-view/src/data/remote.rs` в macOS CI).

## 2.3.0 — 30 декабря 2026

### Новые возможности

- **Экосистема `DimaSter` ↔ `DimaSh`:**
  - Экспорт активной палитры в `$XDG_STATE_HOME/dimas/theme.json` (атомарная запись, отключается флагом `ecosystem.export_theme = false`).
  - Команда диагностики `dimaster doctor [--json]` (проверка бинарников, версий, `theme.json`, конфига и истории `dimash` с правами `0600`, переменных `DIMASTER_SHELL`/`DIMASTER_CAPS`).
  - Меню **Edit config** (`Ctrl+Shift+P`) включает все `.lua` файлы из `~/.config/dimash/` с резервным копированием в `backups/edits/`.
  - При выбранном shell `dimash` терминал не инжектит дублирующие `DIMASTER_ALIASES`.
  - Мастер `dimaster --setup` экспортирует `theme.json` и подсказывает запустить `dimaster doctor` при обнаружении `dimash`.
  - Документация контракта в [docs/ecosystem.md](docs/ecosystem.md) и обновление [docs/UML.md](docs/UML.md).

## 2.2.0 — 20 декабря 2026

### Новые возможности

- **Полный контроль над всеми 17 крейтами через Lua и отключение любой подсистемы:**
  - Добавлены флаги `enabled` (по умолчанию `true`) для `monitor.enabled`, `tools.enabled`, `files.enabled`, `project.enabled`, `native.enabled`, `ui.enabled` и `accessibility_enabled`, а также их проверка в CLI (`dimaster/src/main.rs`).
  - В `dimaster-prompt` (`ui/prompt.lua`) добавлен `separator`; в `dimaster-history` (`ui/history.lua`) вынесены `up_arrow`, `search_mode`, `max_inspect_rows`, `stats_top_limit`, `list_page_step`, `output_page_step`, `show_numbers`, все строки `texts` и символы рамок `box_chars`.
  - В `dimaster-top` (`monitor.*`): `reverse`, `own_only`, `confirm_keys`, `interval_steps`, `sizes.first_interval_ms`, `sizes.page_step` и подключение `labels.hint`.
  - В `dimaster-docker` (`docker.lua`): `log_buffer_lines`, `poll_ms`, `page_step`, `default_tab`, `confirm_keys`, `footer_hint`.
  - В `dimaster-view` (`view.lua`): `page_step`, `preview_width`, `record_json`, `record_hint`, `plot_hint`, `live_search`, `search_case_sensitive`.
  - В низкоуровневых крейтах вынесены дефолты: `Appearance.translucent_alpha` (`dimaster-render`), `FontSystem::set_colr_scale` / `set_emoji_match` (`dimaster-font`), `set_ffmpeg_bin` / `ffmpeg_bin` (`dimaster-image`), `Terminal::set_tab_width` / `set_word_chars` / `set_notification_title` (`dimaster-grid`), `Options.default_table_name` / `default_log_column` / `Limits.size_multiplier` (`dimaster-data`), `set_fallback_language` (`dimaster-i18n`).
  - Создан сводный справочник [docs/lua/settings/control.md](docs/lua/settings/control.md) и обновлены `docs/lua/docker.md`, `docs/lua/view.md`, `docs/lua/settings/monitor.md`, `docs/lua/ui/prompt.md`, `docs/lua/ui/history.md`.

### Документация и качество кода

- Закрыты все **958** предупреждений `missing_docs` настоящими русскими `///`-комментариями во всех 17 крейтах (без `#[allow(missing_docs)]`).
- Устранены 2 GPU clippy-предупреждения в `dimaster-render` (`pipeline.rs`, `renderer.rs`).
- Добавлены недостающие английские переводы в `crates/dimaster-i18n/src/en.tsv`.

## 2.1.0 — 20 декабря 2026

### Новые возможности

- **`dimaster prompt` (нативный аналог `starship` на чистом Rust):** новый крейт `crates/dimaster-prompt` (`#![forbid(unsafe_code)]`) с модулями `username`, `directory` (усечение и подмены), `git_branch` (прямое чтение `.git/HEAD`), `git_status` (настраиваемые символы, включая `!?`), `cmd_duration`, `status`, `time`, `character`, языками (`rust`, `python`, `nodejs`, `golang`, `c`, `java`, `php`), отступом `add_newline`, полной кастомизацией через `ui/prompt.lua` (`enabled = false`, `render(ctx, theme)`), фоллбэком на `ui/starship.toml` и генератором `dimaster prompt init zsh|bash|fish`.
- **`dimaster history` (нативный аналог `atuin` на чистом Rust + SQLite):** новый крейт `crates/dimaster-history` (`#![forbid(unsafe_code)]`) с экранами `Search` (`GLOBAL`/`HOST`/`SESSION`/`DIRECTORY`, `list_order = "bottom_up"`, `arrows_edit`, нумерация `1–9` и `Alt+1..9`), `Inspect` (`Runs`/`Session`/`Stats`), `Output` (просмотр реального вывода команд прямо из `dimaster-grid` без демона), режимами поиска (`FULL`/`PREFIX`/`FUZZY`), полным набором кейбиндов Atuin (`Ctrl+P/N/A/E/B/F/W/U/K/R/S/O/Y/D/G`), импортом из `~/.local/share/atuin/history.db` и `~/.zsh_history`, командой `dimaster history dedupe`, полной кастомизацией через `ui/history.lua` и генераторами `dimaster history init zsh|bash|fish` (с привязкой `Ctrl+R` и стрелки `↑`).
- **`install.sh`:** убрана загрузка внешнего `starship`; при установке скрипт сам определяет текущую оболочку (`zsh`/`bash`/`fish`) и предлагает прописать `dimaster prompt init <shell>` в нужный rc-файл (идемпотентно, без дубликатов); добавлен интерактивный выбор профиля (`release-fast`, `release`, `dev`, также через `DIMASTER_PROFILE`) как при сборке из исходников, так и при скачивании релиза.
- **Release CI (`.github/workflows/ci.yml`):** при релизе собираются все 3 профиля (`release`, `release-fast`, `dev`) и публикуются отдельными архивами (`dimaster-linux-<arch>.tar.gz`, `dimaster-linux-<arch>-release-fast.tar.gz`, `dimaster-linux-<arch>-dev.tar.gz`) с контрольными суммами в `SHA256SUMS`.

### Исправления и рефакторинг

- **`dimaster-history`:** исправлен пустой список в режиме `GLOBAL` (SQLite `1 = '1'`), добавлена нормализация `host:user` → `user@host` при импорте из Atuin.
- **Структура workspace:** файлы в `dimaster-data`, `dimaster-docker`, `dimaster-font`, `dimaster-top`, `dimaster-view` и `dimaster-vt` разложены по смысловым подпапкам (`model/`, `formats/`, `storage/`, `core/`, `remote/`, `ui/`, `discover/`, `raster/`, `shape/`, `collect/`, `data/`, `parse/`, `sink/`) с сохранением публичного API через re-export; обновлена схема в `docs/UML.md`.

## 2.0.1 — 20 декабря 2026

### Исправления

- **`dimaster top` (нативный монитор процессов):** добавлены нижняя F-панель в стиле `htop`, меню настроек (`F2 Setup`), постоянный фильтр (`F4 Filter`, не сбрасывается `Esc` в таблице), меню выбора сортировки (`F6 SortBy`), а подтверждение отправки сигнала (`F9` / `x` / `X`) теперь принимает `y`, `Y`, `н`, `Н` и `Enter` (работает в русской раскладке).
- **`dimaster docker`:** `Enter` теперь открывает содержимое во всех вкладках (`Контейнеры` — shell, `Проекты` — `compose ps -a`, `Образы` — `image inspect`, `Тома` — `volume inspect`, `Сети` — `network inspect`), а клавиша `i` для проектов показывает `compose config` (или `ps -a`). Обновлена нижняя подсказка.
- **`dimaster view` и JSON:** одиночные JSON-объекты теперь отображаются как таблица `key | type | value` вместо одной длинной строки из обрезанных колонок; в режиме `Record` (`Enter`) добавлены pretty-print вложенного JSON и перенос длинных строк по ширине экрана, а также исправлено исчезновение нижней строки статуса (`.take(body)`).
- **Плавный `resize` окна:** `View::resize()` больше не запускает полный `reflow`, `SIGWINCH`, перерисовку canvas и хук `resize` на промежуточные пиксельные события, если размер сетки `cols × rows` не изменился.
- **CLI-флаги совместимости с `foot`/`kitty`/`ghostty`:** добавлены `--title`/`-T`/`--window-title`, `--app-id`, `--working-directory`/`-D`/`--directory`/`-d`, `--fullscreen`/`-F`, `--hold`, `--font`, `--font-size`, `--version`/`-V`/`-v`, разделитель `--` и форма `--flag=value` в любом порядке до команды.

### Производительность

- **Вывод в реальном окне ускорен в 3.55× на потоке 25 МиБ truecolor ANSI-логов** (с 0.810 с / 30.7 МиБ/с до **0.228 с / 109.8 МиБ/с** в стоковом CPU-режиме и **0.233 с / 107.1 МиБ/с** в GPU-режиме; `--headless` — с 0.309 с / 82.5 МиБ/с до **0.194 с / 128.6 МиБ/с**). Замер: AMD Ryzen 7 8845HS, 5–7 прогонов `date +%s%N`, сборка `PGO + fat LTO + target-cpu=native`.
- **Конвейер PTY и блокировки:** разделены потоки чтения и разбора (`read_loop` → ограниченный `sync_channel` → `parse_loop`), `FairMutex` заменён на `parking_lot::Mutex`, освобождение мьютекса выполняется сразу после обработки события, добавлен коалесинг `wake()` раз в 4 мс и дефолтный `fps_limit = 120`.
- **Двойная буферизация снимка экрана:** `Terminal::copy_viewport_into()` переиспользует буфер `frame_term`, чтобы `renderer.prepare()` выполнялся параллельно с разбором PTY без удержания мьютекса.
- **Оптимизация сетки и парсера (чистый безопасный Rust):** O(1) кольцевой буфер `VecDeque<Row>` вместо синхронного сжатия `PackedRow` на каждый `\n`, `Cell` переведён в `Copy` с выносом редких комбинируемых знаков в `Row.extras`, добавлен флаг `Row.has_wide`, безопасный 8-байтный SWAR-скан ASCII и быстрый проход `fast_escape()` для CSI/SGR в `dimaster-vt`.
- **Прочие оптимизации:** ранний выход в `publish_access()` при неактивном адаптере доступности, в `eval_output_hooks()` при отсутствии правил/плагинов и в `visual_order()` при `!look.rtl`.

## 2.0.0 — 13 декабря 2026

### Рендеринг и оконная система

- **CPU — самостоятельный нативный путь по умолчанию.** Растеризация и вывод кадра в `dimaster-render` выполняются собственным CPU-кодом. Для Wayland используются `wl_shm`, `memfd_create`/`mmap` и системный `libwayland-client`; для X11 — `libX11` и `XPutImage`. В этих путях больше нет `wgpu`, `naga`, `softbuffer`, `wayland-client`, `wayland-backend`, `memmap2` и `rustix`.
- **GPU остаётся опцией сборки.** `wgpu` и `naga` подключаются только с `--features gpu`; по умолчанию Cargo собирает CPU-путь. GPU-драйвер и загрузчик Vulkan/OpenGL не нужны бинарнику, собранному без feature `gpu`.
- **Оконный слой переведён на системные API.** Удалены `winit`, `accesskit_winit`, `sctk-adwaita`, `tiny-skia` и `svgtypes`. Цикл событий, создание окна, обработка клавиатуры/мыши, масштабирование и доступность реализованы через собственные модули, `libX11`, `libwayland-client`, `libxkbcommon`, `libc::poll` и `accesskit_unix`. Это не означает полного отсутствия библиотек: приложение по-прежнему использует системные API и библиотеки других подсистем, перечисленные в разделе зависимостей README.
- **Своя растеризация SVG-иконок.** Иконки панели окна разбираются и преобразуются в CPU-маску кодом `crates/dimaster/src/ui/icons.rs`; зависимости `tiny-skia` и `svgtypes` больше не требуются.
- **Безопасное управление памятью оконных буферов.** Размеры и умножения проверяются до выделения/отображения памяти; размер одного CPU-буфера ограничен 256 МиБ. Обработка ошибки регистрации listener у Wayland-буфера освобождает созданные ресурсы.

### Lua и выбор рендерера

- **Настройки рендера разделены по назначению:** `settings/renderer.lua`, `render_pixels.lua`, `render_glyphs.lua`, `render_images.lua` и `render_damage.lua` задают backend, формат пикселей, альфа-режим, размер атласа, сглаживание, изображения, ограничение FPS, плавную прокрутку и историю повреждённых областей.
- **Пользовательские CPU-рендереры на Lua.** `renderers/*.lua` получает безопасные объекты `FrameBuffer` и `CustomFrameRenderer` и может формировать кадр собственным кодом. Ошибка Lua возвращает приложение на встроенный рендерер; стандартный CPU-рендерер можно восстановить из палитры `Super+Shift+P`.
- **Переключение GPU доступно только в feature-сборке.** Палитра показывает действие выбора GPU, когда бинарник собран с `--features gpu`; размер GPU-атласа при изменении пересоздаёт текстуру и bind group, а загрузка глифа проверяет границы.
- **Совместимость конфигурации.** Параметр `renderer` по-прежнему принимается в строковой форме и в виде таблицы. Обычные настройки остаются в отдельных Lua-файлах; переход на 2.0.0 не требует переписывать существующие пользовательские скрипты. Подробные примеры, таблицы значений, обработка ошибок и ограничения API описаны в [руководстве рендерера](docs/lua/settings/renderer.md).

### Структура кода, проверки и производительность

- **Исходники workspace сгруппированы по подсистемам.** `dimaster-config`, `dimaster-grid` и `dimaster-render` получили тематические каталоги; публичные пути крейтов сохранены через re-export. Схема компонентов обновлена в [docs/UML.md](docs/UML.md), а документация Lua и пользовательских настроек — в `docs/`.
- **Функции приложения приведены к лимиту Clippy в 25 строк.** Обработка событий Wayland/X11, раскладок клавиатуры, Lua-рендера и SVG-путей разложена на функции с одной задачей; таблица всех 106 evdev-кодов сохранена без изменений.
- **Проверки:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast`, `cargo check -p dimaster --features gpu` и GitHub Actions CI прошли успешно на commit `542dbb8`.
- **CPU-бенчмарки до и после рефакторинга функций** (Criterion, один и тот же локальный стенд; средние оценки, результаты в микросекундах, кроме обозначенных ms):

  | Сценарий | До | После | Разница |
  |---|---:|---:|---:|
  | Очистка 1920×1080 | 123.72 µs | 118.15 µs | −4.5% |
  | 4 000 сплошных прямоугольников | 243.66 µs | 232.97 µs | −4.4% |
  | 4 000 прямоугольников глифов | 8.2632 ms | 7.9396 ms | −3.9% |
  | Изображение 512×512 | 3.3586 ms | 3.3140 ms | −1.3% |
  | Полоса повреждения 1920×1080 | 312.91 µs | 311.49 µs | −0.5% |
  | Копирование прокрутки 1920×1080 | 223.29 µs | 228.58 µs | +2.4%* |
  | Планирование повреждений, 45 строк | 3.1104 µs | 3.1339 µs | +0.8% |
  | Синтетический кадр 1920×1080, 7 200 ячеек | 15.926 ms | 15.646 ms | −1.8% |

  `*` Для копирования прокрутки разброс измерений не позволяет заключить, что регрессия реальна; Criterion не выявил статистически значимого изменения. CPU-нагрузка полного обновления растёт с площадью повреждённых пикселей: resize и полноэкранный scroll на 4K — отдельный стресс-сценарий, который нельзя оценить по одной цифре 1080p. Эти микробенчмарки измеряют операции CPU-растеризации без построения полной сцены приложением и показа кадра оконной системой; они не являются измерением FPS всего терминала.

## 1.2.6 — 11 декабря 2026

- Полная палитра открывается по `Super+Shift+P`; действие «Палитра команд» доступно в меню «Изменение биндов», где сочетание можно заменить, например, на `Shift+Shift`.
- Исправлено: пользовательские бинды больше не исчезают при предпросмотре или применении скина.

## 1.2.5 — 9 декабря 2026 

- **Привязки модификаторов и одинаковых клавиш (`shift+shift`, `ctrl+ctrl`, одиночные модификаторы):** поддерживается двойной тап, одновременное нажатие левого+правого модификатора и одиночное чистое нажатие (в `keys`, `dimaster.bind` и меню «Изменение биндов»); исправлен разбор цепочек через `>` при пустом поле `mods` в `settings/binds.lua`.

## 1.2.4 — 6 декабря 2026

- **Чистая раскладка `~/.config/dimaster/`:** `dimaster --setup` по умолчанию создаёт только минимальный стартовый набор (`init.lua`, `local.lua`, `lib/`, `settings/*`), флаг `--setup --full` разворачивает остальные шаблоны, файлы утилит и оформления перенесены в `settings/` (`ui.lua`, `binds.lua`), `ui/` (`statusbar.lua`, `draw.lua`, `starship.toml`) и `tools/` (`fetch.lua`, `view.lua`, `docker.lua`, `top.lua`, `tools.lua`) с фоллбэком на прежний корень, а [`migrate`](crates/dimaster-config/src/settings/migrate.rs) переносит старые `*.bak*` в `backups/legacy/` и раскладывает корневые файлы при запуске.

## 1.2.3 — 6 декабря 2026

- **Асинхронный запуск процессов из Lua (`dimaster.spawn`, `dimaster.cancel_spawn`):** фоновые команды выполняются без блокировки окна и возвращают `{ ok, code, stdout, stderr, timed_out }` в callback через `Wake`; добавлены пределы `plugin_spawn_bytes`, `plugin_spawn_timeout_ms`, `plugin_spawn_max`.
- **Расширение `dimaster ctl`:** добавлены команды `notify`, `set-skin`, `set-style`, `run-plugin` и `lua <код>`.
- **Пользовательские WGSL-шейдеры (`renderer = "gpu"`):** поддержка пост-обработки (`window.shader`), фонового процедурного шейдера (`window.shader_bg`) и анимации `time` (`window.shader_animate`), в том числе через `styles/*.lua`, с валидацией через `naga`.
- **AUR и CI:** обновлены `packaging/aur/PKGBUILD` и `packaging/aur/dimaster-bin/PKGBUILD`, добавлен скрипт `packaging/aur/update.sh` (обновление версий/хэшей/`.SRCINFO`), публикация AUR-манифестов в GitHub Release и опциональная отправка в AUR по секрету `AUR_SSH_PRIVATE_KEY`.

## 1.2.2 — 6 декабря 2026

- **Полная кастомизация через Lua и справочник API (`docs/lua/api.md`):**
  - Расширены `Snapshot`, `Effect` и таблица `dimaster`: чтение сетки и состояния (`cursor`, `size`, `mode`, `alternate`, `focused`, `scroll`, `line`, `clipboard`, `theme`, `skin`, `style`, `env`, `row`, `cell`), управление (`copy`, `scroll_by`, `notice`, `set_skin`, `set_style`, `open_window`, `close`), интерактивные диалоги (`pick`, `prompt`, `confirm`) и полная матрица событий (`output`, `mode`, `selection`, `resize`, `theme`, `reload`, `mouse`, `close`).
  - Горячие хуки ввода и рендера: синхронные `on_key` и `on_input` (бюджет `plugin_hot_budget_ms`), быстрые regex-правила вывода `output_rules`, батч-оверлеи ячеек `on_cells` (`CellOverride` в `dimaster-render`).
  - Кликабельные сегменты `statusbar.lua` и фигуры `draw.lua` (`on_click`), пользовательские стили витрины `~/.config/dimaster/styles/*.lua`.
  - Lua-расширения для монитора процессов `top.lua`, CLI-утилит `tools.lua` (`list`, `show`, `find`, `search`, `tree`, `trash`) и truecolor/`bar` в `fetch.lua`.
- **Аудит и исправления стабильности и безопасности:** устранены утечки памяти/текстур GPU/VRAM и потоков, гонки `CLOEXEC` и `TIOCGPTPEER` на Linux, паники на многобайтном UTF-8 и узком окне в `dimaster-top`, баги декодеров PNG/GIF/Sixel, VT-парсера и сброса состояния сетки; модули `dimaster`, `dimaster-config`, `dimaster-grid` и `dimaster-image` разложены по доменным каталогам, обновлён `docs/UML.md`.
- **Исправлено:** превью картинок (Sixel и iTerm, например в yazi) не стирались при печати поверх них.
- **Исправлено:** по SSH `Ctrl+Shift+R` предлагал команды локальной папки; список программ — `project.remote_programs`.
- **Прозрачность без видеокарты:** рендер процессором выводит кадр с альфа-каналом на Wayland и X11, `window.opacity` снова действует (на X11 нужен композитор).

## 1.2.1 — 6 декабря 2026

- **Новый предел** `limits.cpu_frame_history`: сколько прошлых кадров помнит рендер процессором.
- **Документация:** оба рендера описаны в README и справочнике, исправлены устаревшие описания.

## 1.2.0 — 6 декабря 2026

- **Рендер процессором по умолчанию** (`renderer = "cpu"`): Vulkan и драйвер не загружаются, памяти нужно заметно меньше. Прозрачности самого терминала в этом режиме нет; `renderer = "gpu"` возвращает видеокарту. Действует и на настройки без строки `renderer`.
- **Безопасность:** `calamine` обновлён до 0.39 (RUSTSEC-2026-0628: специально собранные `.xls`, `.xlsb` и `.ods` вызывали панику и неограниченное выделение памяти).
- **Доступность:** экранные дикторы (Orca и другие) читают терминал через AT-SPI: окно, терминал, строки текста и курсор (AccessKit, крейт `dimaster-access`). Дерево строится, только когда диктор запущен.
- **Автотесты:** сборка кадра без видеокарты (раскладка ячеек, цвета, инверсия, широкие знаки, подсветка, курсор) и запуск настоящих bash, zsh и fish с метками команд.

## 1.1.0 — 3 декабря 2026

**Настройки и палитра**

- **Палитра команд** (`Ctrl+Shift+P`): разделы с заголовками, пояснения, значки и клавиши справа; разделы, названия, пояснения и значки меняются в Lua (`ui.palette`). Docker в палитре одним пунктом.
- **Меню настроек в палитре:** «Изменить конфиг» (список файлов с пояснениями, открытие в редакторе этой же сессии) и «Изменение биндов» (перепривязка клавиш без выхода в конфиг). Сохранённый `.lua`, в том числе плагин, применяется сразу, плашка сообщает результат или ошибку. Всё в таблице `editing`.
- **Резервные копии:** перед открытием конфига в редакторе и перед записью `binds.lua` копия кладётся в `backups/edits/` (20 последних, настраивается).

**Безопасность и порядок**

- **Защита вставки и набора** (`paste_guard`): опасные команды (`rm -r`, `dd` на устройство, `mkfs`, `curl | sh`, форк-бомба, `DROP TABLE`, `git push --force` и другие) требуют подтверждения при вставке и при `Enter` на набранной руками команде. Правила двух уровней (строгие только `y`, мягкие и `Enter`), исключения `allow`, свои правила и тексты в Lua.
- **Ошибки видно сразу:** у неудачной команды и её вывода красная полоса у левого края (`smart.error_block`), `Ctrl+Shift+L` расшифровывает код выхода.
- **Сброс состояния** (`Ctrl+Shift+Backspace`): цвета, мышь, клавиатурный протокол и форма курсора (из настроек) возвращаются после программы, которая не прибралась; `bracketed paste` возвращается к состоянию shell. На каждом приглашении то же происходит само (`smart.reset_on_prompt`).
- **Вывод в просмотрщике** (`Ctrl+Shift+Y`): JSON, строки JSON, CSV, TSV, markdown и psql, столбцы с разделителем, пробелами или фиксированной ширины открываются в `dimaster view` из вывода последней команды или выделения; любой другой текст открывается по строкам (`view_output`).

**Команды проекта** (`Ctrl+Shift+R`)

- Отдельные разборщики JSON, YAML, TOML, Makefile и justfile: Cargo (рабочее пространство, бинарники, примеры, алиасы), Go (`cmd/*`), Taskfile, poe/pdm/poetry/hatch, Compose по сервисам, менеджер npm по lock-файлу.
- Признаки для Python, JS/TS, C, C++, Java, C#, Kotlin, Swift, PHP, Ruby, Dart, R, Scala, Lua, Shell, MATLAB, Julia, Zig, Objective-C, Perl, Haskell, Solidity, Assembly, Fortran, SQL и Docker.
- Команды программ, которых нет в системе, скрыты (`project.hide_missing`); отдельные файлы без проекта показываются, только если проекта в папке нет (`loose`).

## 1.0.1 — 2 декабря 2026

- **Монитор:** стрелка вверх и `k` не работали, теперь двигают выделение.

## 1.0.0 — 2 декабря 2026

Первый стабильный выпуск.

- **Монитор процессов** (`mon`, `dimaster top`, `Ctrl+Alt+M`): ядра, память, swap, сеть, диски, батарея; таблица с деревом, поиском, сигналами, приоритетом, отметкой нескольких процессов, потоками и подробностями (порты, открытые файлы). Клавиши, колонки, надписи и цвета настраиваются в Lua.
- **Полоса окна**: режим `decorations = "auto"` — в тайловых композиторах её нет, в остальных своя, с SVG-значками и отдельным видом для каждого из восьми стилей. Старое `"none"` от мастера переводится на `"auto"` само, копия остаётся в `backups/`.
- **Docker**: вкладки переключаются стрелками `←` `→` вместо `Tab`.
- **`show`** скрывает HTML-теги, показывает ссылки текстом и выравнивает таблицы Markdown; **`changes`** пишет, когда изменений нет.
- **Меню по `Tab`** продолжает дополнять после закрытых кавычек и не берёт в кавычки кириллицу без пробелов.
- **Установщик** ставит PNG-значок и обновляет кэш значков и ярлыков.
- `dimaster help` и `dimaster mon`.

## 0.4.4 — 29 ноября

- 22 фона со стилями в комплекте.

## 0.4.3 — 29 ноября

- Свои команды вместо отдельных утилит: `j`, `del`, `unpack`, `pack`, `disks`, `usage`, `processes`, `l`, `show`, `changes`, `examples`, `ff`, `search`, `tree`.
- Команды проекта по `Ctrl+Shift+R`.
- Расширенный vi-режим с клавишами в Lua.
- Меньше памяти и меньший размер программы.

## 0.4.2 — 29 ноября

- Картинки не дёргаются при прокрутке.
- Узкое окно уменьшает шрифт, `fetch` не разваливается.
- Флаги команд в меню по `Tab`.

## 0.4.1 — 27 ноября

- Замены плагинам shell: меню по `Tab`, история стрелками, сокращения и алиасы.
- Установщик ставит шрифт и starship и создаёт настройки.
- README на русском.

## 0.4.0 — 27 ноября

- Экран контейнеров `dimaster docker`.
- Помощь при ошибке: права, опечатка, неустановленная программа.
- Тайминги, размеры и защитные пределы настраиваются в Lua.

## 0.3.0 — 27 ноября

- Списки SSH, сниппетов и контейнеров.
- Витрина скинов, восемь стилей, свои фоны, 800+ тем.
- `dimaster view`: CSV, JSON, Parquet, Arrow, Excel, SQLite, LevelDB, SQL-запросы и графики.

## 0.2.0 — 27 ноября

- Пакеты для дистрибутивов, AppImage, ARM, Nix, Flatpak и Docker-образ.
- Плагины на Lua получили клавиши, таймеры и настройки на лету.
- Копирование вывода команды, `Ctrl`+щелчок по ссылкам и файлам, настраиваемый `fetch`.

## 0.1.0 — 26–27 ноября

- Само ядро: разбор escape-последовательностей, сетка, PTY, отрисовка на видеокарте, свой растеризатор шрифтов, лигатуры, цветные эмодзи, письмо справа налево, IME.
- Протоколы клавиатуры и графики Kitty, Sixel, iTerm2; `icat` и `fetch`.
- Настройки и плагины на Lua, перенос из Ghostty, kitty и Alacritty.
- Выделение, поиск, vi-режим, палитра команд, строка статуса, миникарта, управление из консоли.
- Удобный shell без плагинов: подсветка команд, подсказки, автозакрытие скобок.

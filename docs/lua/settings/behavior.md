# Поведение

[← к оглавлению](../README.md)

| Ключ | Тип и значения | По умолчанию |
|---|---|---|
| `renderer` | `"cpu"`, `"gpu"` (`--features gpu`) или таблица `renderer = { ... }`, см. [Рендерер](renderer.md) | `"cpu"` |
| `scrollback` | строк истории; потолок — [`limits.scrollback_max`](limits.md) | `10000` |
| `scrollbar` | полоса прокрутки с метками | `true` |
| `smart` | см. [Умная оболочка](../settings/behavior.md) | включено |
| `widgets` | см. [Виджеты](../interface/statusbar.md) | строка статуса включена |
| `env` | переменные окружения shell: `{ ИМЯ = "значение" }` | `{}` |
| `shell` | команда списком: `{ "/usr/bin/fish", "-l" }` | `$SHELL` |
| `term` | значение `TERM`; свой — `"xterm-dimaster"` | `"xterm-256color"` |
| `rtl` | переставлять иврит и арабский | `true` |
| `images_scroll` | картинки уходят в историю с текстом | `true` |
| `clip_unwrapped` | строки, выведенные без автопереноса (`fetch`, `fastfetch`), при сужении окна обрезаются, а не переламываются; при расширении возвращаются целыми | `true` |
| `copy_on_select` | `"primary"`, `"clipboard"`, `"off"` | `"primary"` |
| `scroll_multiplier` | строк на щелчок колеса, 0.1–50 | `3` |
| `clipboard_write` | программы пишут в буфер обмена (OSC 52) | `true` |
| `clipboard_paste_protection` | предупреждать перед вставкой опасного текста | `true` |
| `mouse_hide_while_typing` | скрывать указатель мыши при наборе текста | `false` |
| `confirm_close` | спрашивать подтверждение перед закрытием окна | `false` |
| `remote_control` | разрешить `dimaster ctl` (применяется при запуске) | `true` |
| `session` | `{ restore = false, history_lines = 2000 }` | выключено |

Читать буфер обмена программам нельзя ни при каких настройках. `session.restore` записывает вывод терминала на диск.

`language`: `"auto"`, `"ru"`, `"en"` или свой код — см. [Языки](../lang/lang.md).

## Умная оболочка

DimaSter сам подключает метки команд к zsh, bash и fish, не меняя ваши dotfiles. Это работает, когда запускается сам shell без аргументов (не для `-e` и не для shell с флагами). На удалённых серверах метки не появляются.

```lua
return {
  scrollbar = true,          -- полоса прокрутки: синие метки команд, красные ошибки, жёлтые находки
  smart = {
    integration = true,
    startup_fetch = true,    -- автоматически запускать `dimaster fetch` при открытии shell
    fetch_early = false,     -- zsh: выводить fetch до чтения .zshrc; тогда не вызывайте в нём clear
    syntax_highlight = true, -- встроенная подсветка вводимых команд (без плагинов shell)
    color_ls = true,         -- цветной `ls` и `LS_COLORS` из коробки
    color_nano = true,       -- подсветка в nano, если нет своего ~/.nanorc (только запуск из shell; не для sudo и git)
    autosuggest = true,      -- призрачные автоподсказки команд из истории (Right / Ctrl+Right)
    autopair = true,         -- умное автозакрытие скобок и кавычек () [] {} "" ''
    not_found = true,        -- «команда не найдена» на языке терминала (zsh, bash, fish)
    ok = "➜ OK",             -- под успешной командой без вывода; "" отключает
    empty = "∅ Ничего не найдено",
    errors = true,           -- код ошибки, если команда ничего не напечатала
    reset_on_prompt = true,  -- на каждом приглашении сбрасывать оставленные программой режимы
    reset_leave_alternate = true, -- ручной сброс возвращает и с альтернативного экрана
    error_block = true,      -- полоса у левого края напротив неудачной команды
    error_block_width = 3,   -- её ширина в пикселях, 1–16
    -- error_block_color = "#f38ba8", -- цвет; без него красный цвет темы
    -- explain_text = "{command}: код {code} — {reason}", -- разбор кода выхода (explain_exit)
    -- explain_empty = "Неудачных команд нет",
    -- reset_notice = "Состояние терминала сброшено", -- плашка после ручного сброса; "" — без неё
    search_tools = { "grep", "rg", "find", "fd", "ls", "locate" },
    long_command = 10,       -- секунды; 0 отключает
    glow = true,             -- пульсация рамки, если окно не в фокусе
    glow_color = "#7aa2f7",
    notify = true,           -- уведомление рабочего стола
    double_alt_sudo = false, -- осторожно: может срабатывать от Alt+Tab
  },
}
```

### Ключи `smart`

| Ключ | По умолчанию | Что делает |
|---|---|---|
| `integration` | `true` | подключать скрипты к zsh, bash, fish; без него нет меток команд |
| `startup_fetch` | `true` | `dimaster fetch` при открытии shell |
| `fetch_early` | `false` | zsh: fetch до `.zshrc` |
| `syntax_highlight` | `true` | подсветка набираемой команды |
| `color_ls` | `true` | цветные `ls`, `grep`, если своих алиасов нет |
| `color_nano` | `true` | подсветка в `nano` |
| `autosuggest` | `true` | призрачные подсказки из истории и исправление опечаток |
| `autopair` | `true` | автозакрытие пар |
| `not_found` | `true` | своё «команда не найдена» |
| `ok` | `"➜ OK"` | строка под успешной командой без вывода |
| `empty` | `"∅ Ничего не найдено"` | поиск ничего не нашёл |
| `errors` | `true` | код ошибки под командой без вывода |
| `reset_on_prompt` | `true` | на каждом приглашении сбрасываются мышь, клавиатурный протокол, цвета и курсор, которые программа оставила включёнными; форма курсора и `bracketed paste` возвращаются к настроенным и выставленным shell, экран не трогается |
| `reset_leave_alternate` | `true` | ручной сброс (`reset_terminal`, `Ctrl+Shift+Backspace`) возвращает и с альтернативного экрана |
| `error_block` | `true` | красная полоса у левого края напротив неудачной команды и её вывода; видна и в истории |
| `error_block_width` | `3` | ширина полосы, пикселей |
| `error_block_color` | красный темы | цвет полосы |
| `explain_text`, `explain_empty` | текст | плашка по `explain_exit`: `{command}`, `{code}`, `{reason}`; и текст, когда неудачных команд нет |
| `reset_notice` | текст | плашка после ручного сброса; `""` — без плашки |
| `search_tools` | `grep`, `rg`, `find`, `fd`, `ls`, `locate` | для кого действует `empty` |
| `long_command` | `10` | с какой длительности (с) считать команду долгой |
| `glow`, `glow_color` | `true`, `"#7aa2f7"` | рамка, когда долгая команда закончилась в фоне |
| `notify` | `true` | уведомление рабочего стола |
| `double_alt_sudo` | `false` | двойной `Alt` добавляет `sudo` |

Связанные таблицы: [`help`](help.md) — приветствие и советы при ошибке, [`tuning`](tuning.md) — тайминги и клавиши подсказок, [`limits`](limits.md) — защитные пределы.

Свои цвета `ls` задаются переменной: `env = { LS_COLORS = "di=1;34:ln=36" }`. Список палитры команд — [`ui.palette.items`](../interface/ui.md).

`empty` показывается, когда программа из `search_tools` ничего не вывела и вернула 0 или 1 (так `grep` сообщает об отсутствии совпадений).

История команд (Ctrl+Shift+H) хранится в памяти окна: по умолчанию 100 команд и 200 строк вывода каждой ([`tuning.memory_commands`, `memory_lines`](tuning.md)), на диск не пишется. `j`/`k` выбор, Enter вставляет команду, `y` копирует вывод.

В окне настроек есть `window.background_dir`: фон выбирается случайно из картинок каталога при запуске и перечитывании настроек.

### Ошибки и сброс состояния

![Красная полоса у неудачной команды и расшифровка кода](../../../assets/screenshots/error-block.webp)

`error_block` рисует полосу у левого края напротив неудачной команды и её вывода, `Ctrl+Shift+L` (`explain_exit`) расшифровывает код выхода. `Ctrl+Shift+Backspace` (`reset_terminal`) возвращает цвета, курсор, мышь и клавиатурный протокол после программы, которая не прибралась; `reset_on_prompt` делает то же на каждом приглашении. Форма курсора возвращается к заданной в `cursor.shape`, а `bracketed paste` к тому, что выставил shell, когда ждал ввод.

![До и после сброса состояния](../../../assets/screenshots/reset-state.webp)

## Приглашение shell и `env`

Приглашение (имя, каталог, версии, время перед `➜`) рисует не терминал, а программа в shell — например, `starship`; её тексты настраиваются в `~/.config/starship.toml`. Чтобы у DimaSter было своё приглашение, не затрагивая другие терминалы:

```lua
-- local.lua
return { env = { STARSHIP_CONFIG = "~/.config/dimaster/starship.toml" } }
```

`env` задаёт любые переменные окружения для shell; `~/` раскрывается. Действует на новые окна.

## История и прокрутка

```lua
return { scrollback = 50000, scroll_multiplier = 5, scrollbar = true }
```

Большая история занимает память: каждая строка хранится целиком.

## Буфер обмена и мышь

| Настройка | Что происходит |
|---|---|
| `copy_on_select = "primary"` | выделенное вставляется средней кнопкой |
| `copy_on_select = "clipboard"` | выделенное сразу доступно по Ctrl+V |
| `copy_on_select = "off"` | только по `Ctrl+Shift+C` |
| `clipboard_paste_protection` | спрашивать перед вставкой текста с управляющими символами или многих строк без bracketed paste |
| `mouse_hide_while_typing` | прятать указатель во время набора |

## Свой shell

```lua
return { shell = { "/usr/bin/fish", "-l" } }
```

Интеграция (подсказки, метки команд, fetch) подключается, только когда команда — сам `zsh`, `bash` или `fish` без дополнительных аргументов.

## Что даёт интеграция и что без неё не работает

Подсказки из истории, копирование вывода последней команды (`Ctrl+Shift+X`), история команд, переход между приглашениями, подсказки под командами и уведомление о долгой команде опираются на метки, которые shell присылает терминалу. На удалённом сервере без интеграции они не появляются.

## Если встроенные функции дублируют плагины zsh

```bash
if [[ $TERM_PROGRAM != dimaster ]]; then
  source /usr/share/zsh/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh
fi
```

То же для подсветки и парных скобок. Либо отключите встроенные: `smart = { autosuggest = false, syntax_highlight = false, autopair = false }`.

## Рендер

По умолчанию используется собственный **CPU-рендерер** (`renderer = "cpu"`): он не загружает драйверы Vulkan/OpenGL и работает напрямую через `wl_shm` (Wayland) и `libX11` (X11) без сторонних графических и оконных крейтов (`wgpu`, `softbuffer`, `winit`). При этом сохраняются прозрачность окна (`ARGB8888`), инкрементальная перерисовка повреждённых полос (`render_damage`), перенос строк при прокрутке и нативный ввод (`libxkbcommon`).

Опциональный GPU-бэкенд (`"gpu"`) доступен в сборках с `--features gpu` и поддерживает переключение между CPU и GPU на лету через палитру команд **`Super+Shift+P`**.

Все раздельные файлы настроек рендера (`settings/renderer.lua`, `settings/render_pixels.lua`, `settings/render_glyphs.lua`, `settings/render_images.lua`, `settings/render_damage.lua`), полный справочник API пользовательских Lua-рендереров (`renderers/*.lua`), автоматический fallback при ошибках Lua и сброс через `Super+Shift+P` подробно описаны на странице [Рендерер и пользовательские Lua-рендереры](renderer.md).

```lua
return { renderer = "cpu" }
```

# Полный справочник Lua API (`dimaster`)

[← к оглавлению](README.md) · [Плагины](plugins/plugins.md) · [Строка статуса](interface/statusbar.md) · [Рисование](interface/draw.md)

Все сценарии настройки и расширения (`init.lua`, `plugins/*.lua`, `statusbar.lua`, `draw.lua`, `styles/*.lua`, `fetch.lua`, `top.lua`, `tools.lua`, `view.lua`, `docker.lua`) работают на встроенном **Lua 5.4**. Системный `package.cpath` отключён: `require(...)` ищет модули внутри `~/.config/dimaster/`.

---

## 1. Контекст запуска (`dimaster.*`)

Доступен во всех Lua-сценариях при наличии каталога настроек:

| Поле / функция | Тип / сигнатура | Описание |
|---|---|---|
| `dimaster.hostname` | `string` | Имя машины в нижнем регистре |
| `dimaster.desktop` | `string` | Окружение рабочего стола (`gnome`, `kde`, `hyprland`, …) |
| `dimaster.session` | `string` | Тип сессии (`wayland`, `x11`, …) |
| `dimaster.ssh` | `boolean` | `true`, если терминал запущен внутри SSH-сессии |
| `dimaster.profile` | `string` | Значение переменной `DIMASTER_PROFILE` |
| `dimaster.config_dir` | `string` | Путь к каталогу конфигов (обычно `~/.config/dimaster`) |
| `dimaster.tr(text)` | `fun(text: string): string` | Перевод строки на текущий язык интерфейса |
| `dimaster.log(msg)` | `fun(msg: string)` | Запись предупреждения в журнал (`stderr`) |

---

## 2. Чтение состояния и сетки (в плагинах, `statusbar.lua`, `draw.lua`)

### Скалярные функции снимка

| Функция | Возвращает | Описание |
|---|---|---|
| `dimaster.title()` | `string` | Заголовок окна от shell/программы |
| `dimaster.cwd()` | `string` | Текущий рабочий каталог (OSC 7 / `/proc`) |
| `dimaster.selection()` | `string` | Выделенный текст в окне |
| `dimaster.screen_text()` | `string` | Текст видимого экрана |
| `dimaster.history()` | `string` | До `plugin_history_lines` (1000) строк истории (в командах, `bind`, `every`, `command`) |
| `dimaster.mode()` | `string` | Текущий режим: `"normal"`, `"search"`, `"vi"`, `"palette"`, `"hint"`, `"history"`, `"picker"`, `"skins"`, `"minimap"`, `"paste"`, `"rebind"`, `"close_confirm"`, `"confirm"` |
| `dimaster.alternate()` | `boolean` | `true`, если открыт альтернативный экран (vim, htop, less…) |
| `dimaster.focused()` | `boolean` | В фокусе ли окно |
| `dimaster.scroll()` | `number` | Отступ прокрутки в историю (0 — живой низ экрана) |
| `dimaster.line()` | `string` | Набираемый текст в текущем приглашении shell |
| `dimaster.clipboard()` | `string` | Текст системного буфера обмена (в командах, `bind`, `every`, `command`, callback'ах) |
| `dimaster.skin()` | `string` | Активный скин витрины (если выбран) |
| `dimaster.style()` | `string` | Активный стиль витрины |
| `dimaster.cursor_shape()` | `string` | Форма курсора: `"block"`, `"underline"`, `"bar"` |

### Структурированные таблицы состояния и сетки

| Функция | Возвращаемая таблица (индексы **с 1**) |
|---|---|
| `dimaster.cursor()` | `{ row: number, col: number, visible: boolean, shape: string }` |
| `dimaster.size()` | `{ rows: number, cols: number, width: number, height: number, cell_width: number, cell_height: number }` |
| `dimaster.theme()` | `{ name: string, foreground: "#rrggbb", background: "#rrggbb", cursor: "#rrggbb", selection: "#rrggbb", skin: string, style: string }` |
| `dimaster.env()` | Таблица `{ KEY = "VALUE", ... }` переменных окружения окна |
| `dimaster.row(y)` | Для видимой строки `1..rows`: `{ text: string, wrapped: boolean }` или `nil` |
| `dimaster.cell(row, col)` | Для ячейки `(1..rows, 1..cols)`: `{ ch: string, fg: "#rrggbb"\|nil, bg: "#rrggbb"\|nil, bold: bool, italic: bool, underline: bool, dim: bool, reverse: bool, wide: bool }` или `nil` |

```lua
-- Пример: прочитать слово или цвет символа под курсором
dimaster.command("inspect_cell", "Проверить ячейку под курсором", function()
  local c = dimaster.cursor()
  local cell = dimaster.cell(c.row, c.col)
  if cell then
    dimaster.notice(string.format("(%d,%d) '%s' fg=%s bold=%s",
      c.row, c.col, cell.ch, tostring(cell.fg), tostring(cell.bold)))
  end
end)
```

---

## 3. Действия и эффекты управления

Все эффекты ставятся в очередь (лимит `plugin_effects`, по умолчанию 256) и применяются после возврата из обработчика:

| Функция | Аргументы | Что делает |
|---|---|---|
| `dimaster.send(text)` | `text: string` | Ввести байты/текст в активный PTY |
| `dimaster.action(name)` | `name: string` | Выполнить [действие терминала](settings/keys.md) (`"copy"`, `"open_palette"`, `"reload_config"`, …) |
| `dimaster.notify(title, body)` | `string, string` | Системное уведомление рабочего стола |
| `dimaster.notice(text)` | `text: string` | Короткая всплывающая плашка внутри самого окна |
| `dimaster.copy(text)` | `text: string` | Скопировать строку в системный буфер обмена |
| `dimaster.scroll_by(lines)` | `lines: number` | Прокрутить историю (`+` вниз, `-` вверх) |
| `dimaster.set(settings)` | `table` | Наложить таблицу настроек поверх конфига без правки файлов |
| `dimaster.reset()` | `()` | Сбросить все настройки, заданные через `dimaster.set` |
| `dimaster.set_skin(name)` | `string \| nil` | Переключить скин витрины (`nil` — вернуть как в настройках) |
| `dimaster.set_style(id)` | `string \| nil` | Переключить встроенный или пользовательский стиль `styles/*.lua` |
| `dimaster.open_window(opts)` | `{ cwd?: string, command?: string } \| nil` | Открыть новое окно терминала |
| `dimaster.close()` | `()` | Закрыть текущее окно |
| `dimaster.output_rules(rules)` | `table[]` | Задать быстрые правила подсветки и триггеров вывода PTY |
| `dimaster.spawn(cmd, args_or_opts, cb)` | `string, table \| fn, fn?` | Асинхронный запуск процесса без блокировки окна (возвращает `id: number`) |
| `dimaster.cancel_spawn(id)` | `id: number` | Принудительно остановить ранее запущенный процесс по `id` |

### Асинхронный запуск процессов (`dimaster.spawn`)

`dimaster.spawn` запускает программу напрямую (`argv`, без shell) в отдельном потоке и возвращает числовой `id`. Когда процесс завершится, `cb(res)` вызывается с таблицей `{ ok = boolean, code = number, stdout = string, stderr = string, timed_out = boolean }`:

- `args_or_opts` может быть либо массивом аргументов (`{ "status", "-s" }`), либо таблицей `{ args = {...}, cwd = "...", env = { KEY = "VAL" }, stdin = "...", timeout_ms = 5000, max_bytes = 65536, on_exit = fn }`.
- Защитные пределы по умолчанию: `plugin_spawn_timeout_ms` (`30000`), `plugin_spawn_bytes` (`1048576`), `plugin_spawn_max` (`16`).

```lua
dimaster.command("git_status_async", "Статус Git без зависаний", function()
  dimaster.spawn("git", { args = { "status", "-sb" }, cwd = dimaster.cwd() }, function(res)
    if res.ok then
      dimaster.notice(res.stdout)
    elseif res.timed_out then
      dimaster.notice("git status: таймаут")
    else
      dimaster.log(res.stderr)
    end
  end)
end)
```

---

## 4. Интерактивные диалоги (`pick`, `prompt`, `confirm`)

| Функция | Параметры | Callback |
|---|---|---|
| `dimaster.pick(opts, cb)` | `opts = { title?: string, items: (string \| { label, value? })[] }` или сразу список | `cb(value, label)` |
| `dimaster.prompt(opts, cb)` | `opts = { title: string, default?: string }` или строка `title` | `cb(text)` |
| `dimaster.confirm(opts, cb)` | `opts = { title: string }` или строка `title` | `cb(accepted: boolean)` |

```lua
dimaster.command("git_checkout", "Быстрое переключение ветки", function()
  local pipe = io.popen("git -C " .. string.format("%q", dimaster.cwd()) .. " branch --format='%(refname:short)' 2>/dev/null")
  local branches = {}
  if pipe then
    for line in pipe:lines() do branches[#branches + 1] = line end
    pipe:close()
  end
  dimaster.pick({ title = "Ветка Git", items = branches }, function(branch)
    dimaster.confirm("Переключиться на " .. branch .. "?", function(ok)
      if ok then dimaster.send("git checkout " .. branch .. "\r") end
    end)
  end)
end)
```

---

## 5. События, команды, клавиши и таймеры

| Регистрация | Описание |
|---|---|
| `dimaster.on(event, fn)` | Подписка на событие |
| `dimaster.command(name, title, fn)` | Команда в палитре (`plugin:<name>`) |
| `dimaster.bind(chord, fn)` | Привязка клавиши раньше конфига (`return false` — отдать дальше) |
| `dimaster.every(seconds, fn)` | Таймер от 1 с (до 16 таймеров) |

### Полная таблица событий `dimaster.on`

| Событие | Аргументы callback | Когда вызывается |
|---|---|---|
| `"startup"` | `""` | Сразу после загрузки плагинов окна |
| `"title"` | `title` | Программа изменила заголовок |
| `"cwd"` | `path` | Сменился рабочий каталог |
| `"command"` | `line, exit, seconds` | Команда завершилась (интеграция shell) |
| `"focus"` | `"true"` / `"false"` | Окно получило или потеряло фокус |
| `"bell"` | `""` | Программа послала сигнал BEL |
| `"notification"` | `body` | Программа прислала OSC-уведомление |
| `"output"` | `line` | При появлении новой непустой строки в терминале |
| `"mode"` | `mode_name` | Смена режима (`"normal"`, `"vi"`, `"search"`, …) |
| `"selection"` | `text` | Изменилось выделение мышью |
| `"resize"` | `"COLSxROWS"` | Изменился размер сетки окна |
| `"theme"` | `name` | Переключён скин или стиль через API |
| `"reload"` | `""` | Успешно перечитан конфиг |
| `"mouse"` | `"Button:col:row"` | Неперехваченный программой клик мыши |
| `"close"` | `""` | Перед закрытием окна |

---

## 6. Горячие хуки ввода, правил вывода и кастомного рендера ячеек

### Клавиатура и ввод (синхронно на потоке окна, бюджет `plugin_hot_budget_ms` = 5 мс)

- `dimaster.on_key(function(ev) ... end)`:
  - `ev = { key, text, chord, shift, ctrl, alt, super_key, repeat_key }`
  - Возврат: `nil`/`false` — пропустить дальше; `true` или `{ consume = true }` — поглотить нажатие; `{ send = "..." }` — отправить другой текст в PTY; `{ action = "..." }` — выполнить действие терминала.
- `dimaster.on_input(function(text, source) ... end)`:
  - Вызывается при наборе обычного текста (`source == "key"`) и при вставке из буфера (`source == "paste"`).
  - Возврат: `false` — отменить ввод/вставку; `string` — подменить текст; `nil` — оставить без изменений.

> При превышении `plugin_hot_budget_ms` или ошибке горячий хук автоматически отключается с записью в лог, чтобы ввод никогда не зависал.

### Быстрые правила вывода PTY (`dimaster.output_rules`)

Регулярные выражения компилируются в Rust один раз: подсветка не вызывает Lua на каждый кадр, а триггеры срабатывают на новых строках вывода.

```lua
dimaster.output_rules({
  { pattern = "ERROR|FATAL|panic", fg = "#ffffff", bg = "#b91c1c", bold = true, notify = "Ошибка в выводе" },
  { pattern = "WARNING", fg = "#f9e2af", underline = true },
  { pattern = "Listening on .*", event = "server_ready" },
})
```

Поля элемента `rules`: `pattern` (обязателен, regex), `fg` / `color`, `bg` / `background`, `bold`, `underline`, `notify` (заголовок уведомления), `action` (имя действия), `event` (имя события для `dimaster.on`). Лимит правил — `plugin_output_rules` (128).

### Батч-оверлей ячеек (`dimaster.on_cells`)

Вызывается при сборке кадра с таблицей `{ rows, cols, dirty_rows }` (1-based) и бюджетом `plugin_hot_budget_ms`. Возвращает список патчей (до `plugin_cell_patches` = 4096):

`{ row = r, col = c, len = n, fg = "#...", bg = "#...", ch = "X", bold = bool, italic = bool, underline = bool, dim = bool, reverse = bool }`

```lua
-- Пример: выделить цветом слово TODO на видимом экране
dimaster.on_cells(function(info)
  local patches = {}
  for r = 1, info.rows do
    local row = dimaster.row(r)
    if row then
      local s = row.text:find("TODO", 1, true)
      if s then
        patches[#patches + 1] = { row = r, col = s, len = 4, fg = "#11111b", bg = "#f9e2af", bold = true }
      end
    end
  end
  return patches
end)
```

---

## 7. Клики UI и отдельные файлы расширения

| Механизм | Справка |
|---|---|
| Клики по `statusbar.lua` и `draw.lua` | Поле `on_click = function() ... end` или `"action:..."`, `"plugin:..."`, `"send:..."` |
| Свои стили витрины (`styles/*.lua`) | [Витрина скинов и стили](themes/skins.md) |
| Свой полный рендерер кадра (`renderers/*.lua`) и настройки рендера | [Рендерер и API Lua-рендерера](settings/renderer.md) (`M.render(fb, background, quads)` + fallback) |
| Монитор процессов (`top.lua`) | [Монитор процессов](settings/monitor.md) |
| Встроенные утилиты (`tools.lua`) | [Утилиты и инструменты](settings/tools.md) |
| Оформление `fetch.lua` | [fetch](fetch/fetch.md) |
| Таблицы и контейнеры (`view.lua`, `docker.lua`) | [view.lua](view.md) · [docker.lua](docker.md) |

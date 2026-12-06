# Вид интерфейса: `ui.lua`

[← к оглавлению](../README.md)

Всё, что рисуется поверх терминала, задаётся таблицей `ui`. Файл `ui.lua` читается сразу после `settings/`, поэтому профили, `hosts/` и `local.lua` могут его перекрыть. Изменения применяются на лету.

| Раздел | Ключи |
|---|---|
| `panel` | `background`, `color`, `selected_background`, `selected_color`, `radius`, `padding`, `opacity` |
| `title` | `padding`, `format` (`{title}`), `align`, `background`, `color`, `buttons`, `buttons_side`, [`icons`](#кнопки-окна) |
| `palette` | `width`, `rows`, `position`, `prompt`, `items`, [разделы, пояснения и значки](../settings/palette.md) |
| `history` | `width` (доля окна), `rows`, `side` |
| `marks` | `hint_color`, `hint_background`, `found`, `current`, `link` |
| `scrollbar`, `minimap` | `width`, `color`, `command`, `error`, `found`, `side` |
| `notice` | плашка после копирования, см. ниже |
| `monitor` | `side`, `position`, `format` (`{process}`, `{cpu}`, `{memory}`) — запущенная программа, `system` (`{cpu}`, `{memory}`) — вся система, пока ничего не запущено, `waiting` — до первых данных |
| `texts` | `vi`, `hint`, `minimap`, `search`, `search_plain`, `search_regex`, `history`, `history_output`, `history_failed` |
| сам `ui` | `prompt_position`: `"top"` или `"bottom"` |

Кнопки заголовка — список `{ action = "close" | "minimize" | "maximize", text = "…", color = "#…" }`; порядок в списке — порядок слева направо, пустой список убирает кнопки.

## Все значения по умолчанию

```lua
-- Вид всего, что рисуется поверх терминала. Здесь перечислены все ключи со
-- значениями по умолчанию: уберите «--» перед нужной строкой и поменяйте.
-- Цвета — "#rrggbb"; не заданный цвет берётся из темы.
-- Строка статуса настраивается отдельно, в statusbar.lua.

return {
  ui = {
    -- prompt_position = "bottom", -- строка поиска и подсказки: top | bottom

    panel = { -- палитра, история, поиск, монитор, адрес ссылки
      -- background = "#292b31",
      -- color = "#d8dee9",
      -- selected_background = "#d8dee9",
      -- selected_color = "#11131a",
      -- radius = 0,
      -- padding = 0,
      -- opacity = 1.0,
    },

    title = { -- своя полоса заголовка
      -- padding = 8,
      -- format = "{title}",
      -- align = "left", -- left | center | right
      -- background = "#11131a",
      -- color = "#d8dee9",
      -- buttons_side = "right",
      -- buttons = { { action = "minimize", text = " — " }, { action = "maximize", text = " □ " }, { action = "close", text = " ✕ " } },
    },

    palette = {
      -- width = 50,
      -- rows = 11,
      -- position = "top", -- top | center | bottom
      -- prompt = " > ",
      -- items = { { title = "Копировать", action = "copy" } }, -- свой список команд
    },

    history = {
      -- width = 0.6,
      -- rows = 10,
      -- side = "right",
    },

    marks = { -- метки на ссылках и подсветки
      -- hint_color = "#11131a",
      -- hint_background = "#e0af68",
      -- found = "#6b5a1e",
      -- current = "#b0620f",
      -- link = "#2f4a7a",
    },

    scrollbar = {
      -- width = 5,
      -- color = "#9aa5ce",
      -- command = "#7aa2f7",
      -- error = "#f7768e",
      -- found = "#e0af68",
      -- side = "right",
    },

    minimap = {
      -- width = 90,
      -- color = "#9aa5ce",
      -- command = "#7aa2f7",
      -- error = "#f7768e",
      -- side = "right",
    },

    monitor = {
      -- side = "right",
      -- position = "top",
      -- format = " {process}  CPU {cpu}%  {memory} ",
      -- system = " система  CPU {cpu}%  {memory} ", -- пока ничего не запущено
      -- waiting = " ожидание ",
    },

    notice = { -- плашка после копирования
      -- copy = true,
      -- primary = false, -- показывать и при простом выделении мышью
      -- text = " ✓ Скопировано: {count} ",
      -- duration = 1200,
      -- side = "right",
      -- position = "bottom",
      -- margin = { x = 10, y = 4 },
      -- свой вид (иначе как у panel): background, color, radius, padding, opacity
    },

    texts = {
      -- vi = " VI: hjkl w b 0 $ g G · v V · y копировать · / поиск · q выход ",
      -- hint = " Метка — открыть, ЗАГЛАВНАЯ — копировать, Esc ",
      -- minimap = " Карта: j/k прокрутка · g/G края · Enter здесь · Esc назад ",
      -- search = " Поиск: {query}_  {position}/{count}  [{kind}, Ctrl+R] ",
      -- search_plain = "текст",
      -- search_regex = "regex",
      -- history = " j/k выбор · Enter вставить · y вывод · q",
      -- history_output = "вывод",
      -- history_failed = "код {code}: {reason}",
    },
  },
}
```

## Плашка после копирования

```lua
ui = {
  notice = {
    text = " 󰅍 Скопировано \n {preview} ({count}) ",
    duration = 1500,                  -- мс, 200–60000
    side = "center",                  -- left | center | right
    position = "top",                 -- top | center | bottom
    margin = { x = 12, y = 12 },
    background = "#a6e3a1", color = "#11111b", radius = 12, padding = 8, opacity = 0.95,
  },
}
```

| Подстановка | Что вставляется |
|---|---|
| `{count}` | число символов |
| `{lines}` | число строк |
| `{preview}` | начало первой строки, до 30 знаков |
| `{target}` | `clipboard` или `primary` (выделение мышью) |

`copy = false` отключает плашку. Простое выделение мышью кладёт текст только в primary (вставка средней кнопкой), поэтому плашки нет; `primary = true` включает её и там. С `copy_on_select = "clipboard"` выделение копирует в обычный буфер, и плашка показывается.

## Рецепты

```lua
-- стеклянные скруглённые панели
return { ui = { panel = { radius = 14, padding = 10, opacity = 0.92, background = "#1e1e2e" } } }
```

```lua
-- палитра по центру со своим списком
return { ui = { palette = { position = "center", width = 40, items = {
  { title = "Поиск", action = "search" },
  { title = "История команд", action = "command_history" },
  { title = "Перечитать настройки", action = "reload_config" },
} } } }
```

```lua
-- кнопки слева, как в macOS
return {
  window = { decorations = "own" },
  ui = { title = { align = "center", buttons_side = "left", buttons = {
    { action = "close", text = " ● ", color = "#f38ba8" },
    { action = "minimize", text = " ● ", color = "#f9e2af" },
    { action = "maximize", text = " ● ", color = "#a6e3a1" },
  } } },
}
```

```lua
-- прокрутка и миникарта слева, монитор снизу
return {
  widgets = { monitor = true, minimap = true },
  ui = { scrollbar = { side = "left", width = 8 }, minimap = { side = "left" },
    monitor = { position = "bottom" } },
}
```

Панели не должны накладываться друг на друга: сквозь верхнюю проступит текст нижней.

## Границы и размеры

Потолки значений этой страницы (радиус, отступы, ширина палитры, число строк, ширина полос, время плашки) и мелкие размеры отрисовки меняются в [`limits`](../settings/limits.md#верхние-границы-настроек-интерфейса). Советы при ошибке показываются той же плашкой `notice`, их тексты — в [`help`](../settings/help.md).

## Кнопки окна

![Кнопки в восьми стилях](../../../assets/screenshots/titlebars.webp)

Каждая кнопка в `ui.title.buttons`: `action` (`minimize`, `maximize`, `close`), `icon` — SVG-путь (атрибут `d`) в квадрате 24×24, `color`, `text` — задаёт ширину кнопки в символах и показывается, если `icon` нет. Порядок списка — порядок на полосе.

| `ui.title.icons` | Что делает | По умолчанию |
|---|---|---|
| `size` | сторона значка в пикселях, `0` — по высоте строки | `0` |
| `line` | толщина линии в единицах квадрата, `0` — залить фигуру | `1.8` |
| `round` | скруглённые концы линий | `true` |
| `backdrop_size` | сторона подложки, `0` — по значку | `0` |
| `backdrop_radius` | скругление подложки | `6` |
| `backdrop_opacity` | заметность подложки, `0` — нет | `0.08` |
| `backdrop_color` | цвет подложки | цвет текста |

```lua
return {
  ui = { title = {
    icons = { size = 16, line = 2.2, backdrop_opacity = 0 },
    buttons = { { action = "close", icon = "M7 7L17 17M17 7L7 17", color = "#ff5f57" } },
  } },
}
```

Выбранный готовый стиль задаёт свою полосу поверх `ui.lua`. Чтобы изменить её при выбранном стиле, передайте те же таблицы через `dimaster.set` в плагине: плагины важнее стиля.

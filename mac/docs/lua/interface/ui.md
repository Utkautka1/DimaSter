# Внешний вид интерфейса (`ui.lua`)

[← к оглавлению](../README.md)

Все элементы пользовательского интерфейса, рисуемые поверх сетки терминала (палитра, история команд, поиск, полоса прокрутки, миникарта, заголовок CSD, метки ссылок, плашки уведомлений, мини-монитор ресурсов и системные подсказки), настраиваются через таблицу `ui` в файле `~/.config/dimaster/ui.lua`. Так как `ui.lua` читается сразу после каталога `settings/`, профили, `hosts/` и `local.lua` могут точечно перекрыть любой его параметр, и все правки применяются на лету.

> **Новичку — с чего начать:**  
> 1. Откройте `ui.lua` — по умолчанию в нём закомментированы все ключи с подсказками; достаточно убрать `--` перед нужной строкой.  
> 2. Чтобы скруглить все всплывающие окна и добавить прозрачность, начните с `ui.panel = { radius = 12, padding = 8, opacity = 0.92 }`.  
> 3. Чтобы настроить кастомный заголовок окна с векторными иконками кнопок (отрисовываются собственным нативным растеризатором SVG без сторонних графических библиотек), используйте `ui.title.buttons` и `ui.title.icons`.

---

## Содержание

1. [Структура таблицы `ui`](#структура-таблицы-ui)
2. [Полный шаблон со значениями по умолчанию](#полный-шаблон-со-значениями-по-умолчанию)
3. [Плашка уведомлений (`ui.notice`)](#плашка-уведомлений-uinotice)
4. [Заголовок окна и векторные иконки кнопок (`ui.title`)](#заголовок-окна-и-векторные-иконки-кнопок-uititle)
5. [Взаимодействие с пределами (`limits`) и готовыми стилями](#взаимодействие-с-пределами-limits-и-готовыми-стилями)
6. [Готовые рецепты](#готовые-рецепты)
7. [Диагностика и частые проблемы](#диагностика-и-частые-проблемы)
8. [Связанные документы](#связанные-документы)

---

## Структура таблицы `ui`

| Подраздел | Основные ключи | За что отвечает |
|---|---|---|
| `ui` (верхний уровень) | `prompt_position` (`"top"` \| `"bottom"`) | Расположение строки поиска и подсказки режимов |
| `ui.panel` | `background`, `color`, `selected_background`, `selected_color`, `radius`, `padding`, `opacity` | Общий стиль всплывающих окон (палитра, история, поиск, превью ссылки, мини-монитор) |
| `ui.title` | `padding`, `format` (`{title}`), `align`, `background`, `color`, `buttons`, `buttons_side`, `icons` | Полоса заголовка при `window.decorations = "own"` |
| `ui.palette` | `width`, `rows`, `position`, `prompt`, `items`, разделы/иконки | Настройка командной палитры (см. подробный справочник [`settings/palette.md`](../settings/palette.md)) |
| `ui.history` | `width` (доля окна `0..1`), `rows`, `side` (`"left"` \| `"right"`) | Геометрия списка истории команд (`Ctrl+Shift+H`) |
| `ui.marks` | `hint_color`, `hint_background`, `found`, `current`, `link` | Цвета меток `hint_mode`, результатов поиска и подчёркивания ссылок |
| `ui.scrollbar`, `ui.minimap` | `width`, `color`, `command`, `error`, `found`, `side` | Внешний вид полосы прокрутки и миникарты (в т.ч. цвета маркеров команд, ошибок и совпадений поиска) |
| `ui.notice` | `copy`, `primary`, `text`, `duration`, `side`, `position`, `margin`, стиль панели | Плашка подтверждения копирования и подсказок |
| `ui.monitor` | `side`, `position`, `format` (`{process}`, `{cpu}`, `{memory}`), `system` (`{cpu}`, `{memory}`), `waiting` | Компактный угловой виджет ресурсов (`widgets.monitor`) |
| `ui.texts` | `vi`, `hint`, `minimap`, `search`, `search_plain`, `search_regex`, `history`, `history_output`, `history_failed` | Строки подсказок и шаблонов статусной информации режимов |

---

## Полный шаблон со значениями по умолчанию

Скопируйте нужный блок в `~/.config/dimaster/ui.lua` или `local.lua` и раскомментируйте требуемые строки (HEX-цвета `"#rrggbb"`; не заданный цвет берётся из темы):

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

---

## Плашка уведомлений (`ui.notice`)

Плашка появляется после копирования текста и используется для отображения кратких сообщений (в том числе советов [`help`](../settings/help.md) и уведомлений hot-reload):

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

| Подстановка в `text` | Значение |
|---|---|
| `{count}` | Количество скопированных символов |
| `{lines}` | Количество строк |
| `{preview}` | Начало первой строки (до 30 символов) |
| `{target}` | `"clipboard"` или `"primary"` (выделение мышью) |

- `copy = false` отключает плашку копирования.
- По умолчанию простое выделение мышью копирует в primary selection без показа плашки (`primary = false`); включите `primary = true` либо `copy_on_select = "clipboard"` в [`behavior.md`](../settings/behavior.md), чтобы видеть уведомление всегда.

---

## Заголовок окна и векторные иконки кнопок (`ui.title`)

![Кнопки в восьми стилях](../../../assets/screenshots/titlebars.webp)

- `ui.title.buttons` задаёт список кнопок в порядке слева направо (пустой список `{}` полностью убирает кнопки): `{ action = "close" | "minimize" | "maximize", icon?, text?, color? }`.
- `icon` принимает атрибут `d` SVG-пути в координатном квадрате `24×24` и растеризуется **встроенным CPU-растеризатором SVG** (без внешних библиотек). Если `icon` опущен, отображается строка `text` (она же определяет ширину кнопки в символах).

| Ключ `ui.title.icons` | Тип | По умолчанию | Описание |
|---|---|---|---|
| `size` | `number` | `0` | Сторона значка в пикселях (`0` — подбирается автоматически по высоте строки). |
| `line` | `number` | `1.8` | Толщина обводки контура в единицах сетки `24×24`; `0` — залить замкнутую фигуру. |
| `round` | `boolean` | `true` | Скруглённые концы и стыки штрихов (`line_cap = round`). |
| `backdrop_size` | `number` | `0` | Сторона фоновой подложки кнопки (`0` — подгоняется под размер значка). |
| `backdrop_radius` | `number` | `6` | Радиус скругления фоновой подложки. |
| `backdrop_opacity` | `number` | `0.08` | Прозрачность подложки (`0` — не рисовать подложку). |
| `backdrop_color` | `string \| nil` | Цвет текста | HEX-цвет подложки кнопок заголовка. |

---

## Взаимодействие с пределами (`limits`) и готовыми стилями

- Верхние защитные пределы радиусов, отступов, ширины полосы прокрутки, палитры, числа строк и длительности плашек можно изменить в [`settings/limits.md`](../settings/limits.md#верхние-границы-настроек-интерфейса).
- Панели не должны перекрываться в одном и том же углу экрана (например, монитор и статусбар в одном краю), иначе полупрозрачные слои наложатся друг на друга.
- Выбранный в витрине [`skins.md`](../themes/skins.md) готовый стиль перекрывает `ui.title` и настройки оформления из `ui.lua`. Чтобы применить правки поверх выбранного стиля, устанавливайте их через `dimaster.set` в плагине (плагины важнее стиля).

---

## Готовые рецепты

### 1. Стеклянные скруглённые панели

```lua
-- стеклянные скруглённые панели
return { ui = { panel = { radius = 14, padding = 10, opacity = 0.92, background = "#1e1e2e" } } }
```

### 2. Палитра по центру со своим списком команд

```lua
-- палитра по центру со своим списком
return {
  ui = {
    palette = {
      position = "center",
      width = 40,
      items = {
        { title = "Поиск", action = "search" },
        { title = "История команд", action = "command_history" },
        { title = "Перечитать настройки", action = "reload_config" },
      },
    },
  },
}
```

### 3. Кнопки заголовка слева в стиле macOS

```lua
-- кнопки слева, как в macOS
return {
  window = { decorations = "own" },
  ui = {
    title = {
      align = "center",
      buttons_side = "left",
      buttons = {
        { action = "close", text = " ● ", color = "#f38ba8" },
        { action = "minimize", text = " ● ", color = "#f9e2af" },
        { action = "maximize", text = " ● ", color = "#a6e3a1" },
      },
    },
  },
}
```

### 4. Векторный SVG-крестик и прокрутка с миникартой слева

```lua
return {
  ui = {
    title = {
      icons = { size = 16, line = 2.2, backdrop_opacity = 0 },
      buttons = { { action = "close", icon = "M7 7L17 17M17 7L7 17", color = "#ff5f57" } },
    },
  },
}
```

```lua
-- прокрутка и миникарта слева, монитор снизу
return {
  widgets = { monitor = true, minimap = true },
  ui = {
    scrollbar = { side = "left", width = 8 },
    minimap = { side = "left" },
    monitor = { position = "bottom" },
  },
}
```

---

## Диагностика и частые проблемы

| Проблема | Вероятная причина | Как исправить |
|---|---|---|
| Правки в `ui.title` или `ui.panel` не применяются | В витрине выбран один из 8 готовых стилей (`Ctrl+Shift+K`), либо выключены свои рамки `decorations = "none"` | Для заголовка включите `window.decorations = "own"`, а стиль в витрине переведите в «Как в настройках». |
| Сквозь полупрозрачную панель просвечивает другой элемент | Панели (например `monitor` и `statusbar` или `scrollbar` и `minimap`) прижаты к одной стороне и углу | Разведите их по разным углам (`side = "left"` / `side = "right"`, `position = "top"` / `"bottom"`). |
| Радиус `radius = 50` или `width = 300` обрезался до меньшего значения | Сработали защитные потолки из `limits` | Увеличьте нужные максимумы в [`settings/limits.md`](../settings/limits.md). |

---

## Связанные документы

- [Палитра команд (`settings/palette.md`)](../settings/palette.md) — подробная настройка разделов, иконок и скрытых пунктов
- [Строка статуса (`interface/statusbar.md`)](statusbar.md) — `widgets` и `statusbar.lua`
- [Ограничения (`settings/limits.md`)](../settings/limits.md) — защитные потолки UI-параметров
- [Витрина скинов (`themes/skins.md`)](../themes/skins.md) — приоритет стилей над `ui.lua`
- [Окно (`settings/window.md`)](../settings/window.md) — `window.decorations = "own"`

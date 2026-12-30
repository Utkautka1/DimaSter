# Системная сводка при запуске (`dimaster fetch` и `fetch.lua`)

[← к оглавлению](../README.md)

Утилита `dimaster fetch` собирает сведения об ОС, ядре, оборудовании, пакетах и аптайме нативном Rust-кодом (без медленных сторонних скриптов), а макет и оформление берёт из `~/.config/dimaster/fetch.lua`. Если файл отсутствует или содержит ошибку Lua, используется встроенный шаблон. Помимо ASCII/текстового логотипа `fetch` умеет отображать в терминале растровые картинки и случайные аватары с автоматической подгонкой и рамками.

> **Новичку — с чего начать:**  
> 1. Запустите `dimaster fetch` в окне терминала (или перезапустите окно — с включённым `smart.startup_fetch` он выводится автоматически при старте).  
> 2. Для красивых иконок требуется шрифт **Nerd Font** (настройка в [`font.md`](../settings/font.md)).  
> 3. Чтобы вывести свою картинку или папку со случайными изображениями, создайте `~/.config/dimaster/fetch.lua` с полями `image` или `random` и таблицей `picture`.

---

## Содержание

1. [Автозапуск и совместимость с `.zshrc` / `fastfetch`](#автозапуск-и-совместимость-с-zshrc--fastfetch)
2. [Глобальные функции и таблица `info` внутри `fetch.lua`](#глобальные-функции-и-таблица-info-внутри-fetchlua)
3. [Возвращаемая таблица и параметры `picture`](#возвращаемая-таблица-и-параметры-picture)
4. [Ускорение старта и кеширование GPU](#ускорение-старта-и-кеширование-gpu)
5. [Готовые рецепты](#готовые-рецепты)
6. [Диагностика и частые проблемы](#диагностика-и-частые-проблемы)
7. [Связанные документы](#связанные-документы)

---

## Автозапуск и совместимость с `.zshrc` / `fastfetch`

При наличии [интеграции с shell](../settings/behavior.md) DimaSter запускает `fetch` самостоятельно на старте сессии, поэтому добавлять `dimaster fetch` в `~/.zshrc` или `~/.bashrc` **не нужно** (иначе вывод продублируется).

Если у вас в файле инициализации shell уже прописан вызов `fastfetch` или `neofetch`, ограничьте его для остальных терминалов:

```bash
if [[ $TERM_PROGRAM != dimaster ]]; then fastfetch; fi
```

Отключить автоматический `fetch` в DimaSter можно в настройках поведения (`local.lua`):

```lua
return { smart = { startup_fetch = false } }
```

---

## Глобальные функции и таблица `info` внутри `fetch.lua`

Скрипт выполняется в полной среде Lua (доступна стандартная библиотека, включая `io.popen` и `os`) и получает готовый набор помощников:

| Объект / функция | Тип / аргументы | Назначение и возможные значения |
|---|---|---|
| `info` | `table` | Поля: `user`, `host`, `os`, `kernel`, `uptime`, `packages`, `shell`, `desktop`, `session`, `terminal`, `cpu`, `gpu`, `memory`, `disk`, `arch`, `term`, `lang`. Если поле не удалось определить, оно равно `nil` — проверяйте перед конкатенацией! |
| `tr(text)` | `fun(string) -> string` | Переводит системную метку на активный [язык интерфейса](../lang/lang.md). |
| `color(style, text)` | `fun(string, string) -> string` | Окрашивает строку. Поддерживаются ANSI-имена (`black`..`white`, `bright_black`..`bright_white`), стили (`bold`, `dim`, `italic`, `underline`) и truecolor `"#rrggbb"`. |
| `bar(percent, width?)` | `fun(number, integer?) -> string` | Возвращает текстовый прогресс-бар вида `[####------]`. |
| `dimaster` | `table` | Контекст терминала. |

---

## Возвращаемая таблица и параметры `picture`

Скрипт `fetch.lua` должен вернуть таблицу со следующими полями:

| Поле результата | Тип | По умолчанию | Допустимые значения / описание |
|---|---|---|---|
| `lines` | `string[]` | Встроенные строки | Массив строк правой информационной колонки. |
| `logo` | `string[]` | Логотип дистрибутива | Строки текстового / ASCII логотипа слева (если не заданы `image`/`random`). |
| `image` | `string \| nil` | `nil` | Путь к картинке (`png`, `jpg`, `jpeg`, `webp`, `gif`) вместо текстового логотипа. Перекрывается CLI-флагом `dimaster fetch --logo файл`. |
| `random` | `string \| nil` | `nil` | Путь к папке с картинками; выбирает случайный файл при каждом запуске (без повторения прошлого подряд). Имеет больший приоритет, чем `image`. |
| `logo_width` | `integer` | `22` | Ширина левой колонки в ячейках терминала (если не задан `picture`, высота картинки берётся как половина `logo_width`). |
| `picture` | `table \| nil` | `nil` | Тонкая настройка рамки и масштабирования изображения (доступно внутри DimaSter). |

### Поля вложенной таблицы `picture`

| Поле `picture` | Тип | По умолчанию | Допустимые значения и пояснение |
|---|---|---|---|
| `width`, `height` | `integer` | По `logo_width` | Размеры области изображения в ячейках терминала. |
| `position` | `string` | `"left"` | Расположение относительно текста: `"left"`, `"right"` или `"top"`. |
| `gap` | `integer` | `4` | Отступ между картинкой и строками. |
| `top`, `left` | `integer` | `0`, `0` | Дополнительное смещение от края. |
| `fit` | `string` | `"cover"` | Способ вписывания (действует только внутри DimaSter): `"cover"` (заполнить с обрезкой), `"contain"` (вместить целиком), `"stretch"` (растянуть). |
| `border` | `string` | `"none"` | Стиль рамки вокруг картинки: `"rounded"`, `"single"`, `"double"`, `"heavy"`, `"none"` либо строка из 6 своих символов (порядок: левый верх, правый верх, левый низ, правый низ, горизонталь, вертикаль). |
| `border_color` | `string` | Из палитры | Имя цвета или HEX `"#rrggbb"`. |

---

## Ускорение старта и кеширование GPU

- Название видеокарты кешируется в `~/.cache/dimaster/fetch-gpu` до изменения оборудования, чтобы не вызывать тяжёлый перебор PCI на каждом открытии окна.
- Чтобы запускать `fetch` параллельно с чтением `~/.zshrc` (не дожидаясь прогрева shell):
  ```lua
  return { smart = { fetch_early = true } }
  ```
- Вызов сторонних команд через `io.popen` в `fetch.lua` замедляет появление приветствия пропорционально времени их работы.

---

## Готовые рецепты

### 1. Картинка с веткой Git, цветом и статистикой

```lua
local branch = io.popen("git branch --show-current 2>/dev/null"):read("l")
return {
  lines = {
    color("bold", info.os or "Linux"),
    "RAM  " .. (info.memory or "?"),
    "git  " .. (branch or "-"),
  },
  image = "~/Pictures/me.png",
  logo_width = 30,
}
```

### 2. Случайный аватар из папки с закруглённой рамкой

```lua
local lines = { color("bold", info.user .. "@" .. info.host) }
if info.os then lines[#lines + 1] = "OS   " .. info.os end
if info.memory then lines[#lines + 1] = "RAM  " .. info.memory end

return {
  lines = lines,
  random = "~/avatars",   -- папка с png, jpg, jpeg, webp, gif
  picture = {
    width = 34, height = 17,   -- в ячейках
    position = "left",         -- left | right | top
    gap = 4, top = 1, left = 0,
    fit = "cover",             -- cover | contain | stretch
    border = "rounded",        -- rounded | single | double | heavy | none | 6 символов
    border_color = "magenta",
  },
}
```

### 3. Минималистичный текстовый логотип с нуля + внешний IP

```lua
local function run(command)
  local pipe = io.popen(command)
  if not pipe then return nil end
  local out = pipe:read("l")
  pipe:close()
  return out
end

local lines = { color("bold", color("magenta", info.user .. "@" .. info.host)) }
local function row(title, value)
  if value then lines[#lines + 1] = color("blue", title) .. "  " .. value end
end
row("OS", info.os)
row("Up", info.uptime)
row("RAM", info.memory)
row("IP", run("hostname -i 2>/dev/null"))

return {
  lines = lines,
  logo = { "  /\\  ", " /  \\ " },
  logo_width = 10,
}
```

---

## Диагностика и частые проблемы

| Проблема | Вероятная причина | Как исправить |
|---|---|---|
| Ошибка `attempt to concatenate a nil value` при старте | Одно из полей `info` (например `gpu` или `packages`) не определено в окружении/контейнере | Всегда оборачивайте поля: `(info.gpu or "n/a")` или проверяйте через `if info.X then ...`. |
| Картинка в `fetch` не показывается или выглядит пиксельной/сбитой | Отключена отрисовка картинок в рендерере либо файл повреждён | Проверьте `renderer.images.enabled = true` в [`renderer.md`](../settings/renderer.md) и пути без пробелов/битых ссылок. |
| При открытии терминала вывод `fetch` появляется дважды | Одновременно включён `smart.startup_fetch` и есть вызов в `~/.zshrc` | Уберите вызов из rc-файла (или проверьте `TERM_PROGRAM != dimaster`), либо отключите `smart.startup_fetch = false`. |

---

## Связанные документы

- [Шрифты (`settings/font.md`)](../settings/font.md) — выбор Nerd Font для иконок `fetch`
- [Рендерер и изображения (`settings/renderer.md`)](../settings/renderer.md) — фильтрация (`image_nearest`), лимиты и вывод картинок в CPU/GPU
- [Поведение оболочки (`settings/behavior.md`)](../settings/behavior.md) — `smart.startup_fetch` и `smart.fetch_early`
- [Витрина скинов (`themes/skins.md`)](../themes/skins.md) — палитра цветов, используемая в `fetch`

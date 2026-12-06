# fetch

[← к оглавлению](../README.md)

`dimaster fetch` собирает сведения на Rust, а оформление берёт из `fetch.lua`. Без файла или при ошибке в нём используется встроенный вариант.

Доступно в скрипте:

- `info`: `user`, `host`, `os`, `kernel`, `uptime`, `packages`, `shell`, `desktop`, `session`, `terminal`, `cpu`, `gpu`, `memory`, `disk`, `arch`, `term`, `lang`. Неизвестное — `nil`.
- `tr(текст)`: перевод на язык терминала.
- `color(имя_или_hex, текст)`: ANSI (`black`..`white`, `bright_black`..`bright_white`, `bold`, `dim`, `italic`, `underline`) или truecolor `"#rrggbb"`.
- `bar(проценты, ширина?)`: текстовый прогресс-бар `[####------]`.
- `dimaster` — контекст; весь стандартный Lua, включая `io.popen` для своих сведений.

Скрипт возвращает:

| Поле | Содержимое |
|---|---|
| `lines` | строки справа |
| `logo` | строки текстового логотипа слева |
| `image` | путь к картинке вместо логотипа |
| `logo_width` | ширина левой колонки в ячейках (по умолчанию 22) |

```lua
local branch = io.popen("git branch --show-current 2>/dev/null"):read("l")
return {
  lines = { color("bold", info.os), "RAM  " .. (info.memory or "?"), "git  " .. (branch or "-") },
  image = "~/Pictures/me.png",
  logo_width = 30,
}
```

`dimaster fetch --logo файл` перекрывает `image`.

## Картинка: случайная, размер, положение, рамка

```lua
return {
  lines = lines,
  random = "~/avatars",   -- только путь к папке: png, jpg, jpeg, webp, gif
  picture = {
    width = 34, height = 17,   -- в ячейках
    position = "left",         -- left | right | top
    gap = 4, top = 1, left = 0,
    fit = "cover",             -- cover (обрезать) | contain (вписать) | stretch
    border = "rounded",        -- rounded | single | double | heavy | none | 6 своих символов
    border_color = "magenta",
  },
}
```

`random` берёт новую картинку при каждом запуске (прошлая не повторяется) и важнее `image`. Без `picture` ширина берётся из `logo_width`, высота — половина ширины. Шесть своих символов рамки идут так: левый верхний, правый верхний, левый нижний, правый нижний, горизонтальный, вертикальный. Картинки вписывает сам DimaSter, в других терминалах `fit` не действует.

При открытии DimaSter запускает `fetch` сам (с интеграцией shell), поэтому вызывать `dimaster fetch` в `~/.zshrc` не нужно — выйдет два вывода. Если там запускается fastfetch, оставьте его для других терминалов:

```bash
if [[ $TERM_PROGRAM != dimaster ]]; then fastfetch; fi
```

## Свой макет с нуля

```lua
local lines = { color("bold", color("magenta", info.user .. "@" .. info.host)) }
local function row(title, value)
  if value then lines[#lines + 1] = color("blue", title) .. "  " .. value end
end
row("OS", info.os)
row("Up", info.uptime)
row("RAM", info.memory)
return { lines = lines, logo = { "  /\\  ", " /  \\ " }, logo_width = 10 }
```

Неизвестное значение равно `nil`, поэтому проверяйте его перед склейкой строк.

## Свои сведения

```lua
local function run(command)
  local pipe = io.popen(command)
  local out = pipe:read("l")
  pipe:close()
  return out
end
return { lines = { "kernel  " .. info.kernel, "ip  " .. (run("hostname -i 2>/dev/null") or "-") } }
```

Каждая внешняя программа замедляет появление `fetch`.

## Скорость

Название видеокарты запоминается в `~/.cache/dimaster/fetch-gpu` до смены железа. Чтобы `fetch` не ждал ваш `.zshrc`:

```lua
return { smart = { fetch_early = true } }
```

Отключить автозапуск: `smart = { startup_fetch = false }`.

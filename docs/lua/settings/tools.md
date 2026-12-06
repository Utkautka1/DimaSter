# Корзина, архивы, диски и процессы

[← к оглавлению](../README.md)

## Команды

| Команда | Что делает |
|---|---|
| `del файл…` | переносит в корзину, общую с файловыми менеджерами |
| `del --list` | что лежит в корзине и откуда |
| `del --restore имя` | возвращает на прежнее место |
| `unpack архив…` | распаковывает каждый архив в новую папку |
| `pack архив файл…` | упаковывает; формат по окончанию имени |

| `disks` | свободное место на дисках |
| `usage [папка]` | что занимает место, крупное сверху |
| `processes [часть]` | процессы по занятой памяти, можно отобрать по имени |

`rm` не меняется. Корзина ничего не удаляет безвозвратно и не перезаписывает при возврате. Файлы с другого диска не переносятся: команда сообщит об ошибке и оставит их на месте. Архивами занимаются `tar`, `unzip`, `zip`, `7z`, они должны быть установлены.

## Таблица `tools`

| Ключ | Что делает | По умолчанию |
|---|---|---|
| `trash` | имя команды корзины; `""` — не заводить | `"del"` |
| `unpack` | имя команды распаковки | `"unpack"` |
| `pack` | имя команды упаковки | `"pack"` |
| `unpackers` | окончание → команда с `{file}` и `{dir}` | tar, zip, 7z, rar |
| `packers` | окончание → команда с `{file}` и `{files}` | tar, zip, 7z |
| `disks` | имя команды дисков | `"disks"` |
| `usage` | имя команды размеров | `"usage"` |
| `processes` | имя команды процессов | `"processes"` |
| `rows` | сколько строк в `usage` и `processes` | `15` |
| `bar_width` | ширина полосы, не больше 200 | `20` |
| `skipped_filesystems` | типы, не считающиеся дисками | `{ "squashfs" }` |
| `bar_full`, `bar_empty` | знаки заполненной и пустой части полосы | `█`, `░` |
| `trash_dir` | своя папка корзины; `""` — общая с файловыми менеджерами | `""` |

Занятое имя команды не перехватывается.

```lua
return {
  tools = {
    trash = "t",
    unpackers = { [".deb"] = { "ar", "x", "{file}", "--output={dir}" } },
  },
}
```

## Расширение через `tools.lua`

Файл `~/.config/dimaster/tools.lua` позволяет управлять выводом `list`, `show`, `find`/`search`/`tree` и защитой `trash`:

| Хук | Сигнатура | Назначение |
|---|---|---|
| `list_entry` | `fun(entry) -> { label?, style?, skip? }` | `entry = { name, kind, size, ext }`; меняет подпись, SGR-цвет или скрывает запись в `dimaster list` |
| `show_line` | `fun(path, ext, line_no, text) -> string?` | преобразует строку вывода `dimaster show` |
| `explore_skip` | `fun(path, is_dir) -> boolean` | пропустить путь в `dimaster find` / `search` / `tree` |
| `trash_allow` | `fun(path) -> boolean \| string` | вернуть `false` или текст причины, чтобы запретить удаление в `dimaster trash` |

```lua
-- ~/.config/dimaster/tools.lua
local tools = {}

function tools.explore_skip(path, is_dir)
  return is_dir and path:match("/dist$") ~= nil
end

function tools.trash_allow(path)
  if path:match("%.env$") then return "Защищённый файл .env" end
  return true
end

function tools.list_entry(entry)
  if entry.ext == "lock" then return { style = "2" } end
end

return tools
```

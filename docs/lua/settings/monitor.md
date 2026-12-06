# Монитор процессов: `monitor`

[← к оглавлению](../README.md)

`Ctrl+Alt+M` открывает монитор в новом окне (действие [`processes`](keys.md), есть и в палитре команд). Ещё его запускает `mon` в окне DimaSter (из любого терминала — `dimaster top` или `dimaster mon`).

![Монитор mon](../../../assets/screenshots/monitor.webp)

 Сверху ядра процессора с частотой и температурой, память, swap, нагрузка, аптайм, сеть, диски и батарея; ниже процессы. Чего система не сообщает, того на экране нет. Работает только в Linux.

## Клавиши

| Действие | По умолчанию | Что делает |
|---|---|---|
| `up`, `down` | стрелки, `k`, `j` | выбрать процесс |
| `page_up`, `page_down` | `PageUp`, `PageDown`, `Ctrl+U`, `Ctrl+D` | на страницу |
| `top`, `bottom` | `Home`, `g`, `End`, `G` | в начало и конец |
| `search` | `/`, `F3` | поиск по команде или PID; `Enter` оставить, `Esc` снять |
| `sort` | `s`, `F6` | следующая колонка сортировки |
| `reverse` | `r` | обратный порядок |
| `tree` | `t`, `F5` | дерево |
| `user` | `u` | только свои процессы |
| `pause` | пробел, `p` | остановить обновление |
| `kill` | `x` | SIGTERM, с подтверждением |
| `kill_hard` | `X` | SIGKILL, с подтверждением |
| `signals` | `K`, `F9` | меню сигналов; `Enter` отправить |
| `tag`, `untag` | `m`, `U` | отметить процесс, снять все отметки: сигналы и приоритет идут отмеченным |
| `nice_down`, `nice_up` | `-`, `F7`, `+`, `F8` | выше или ниже приоритет; повышать может только root |
| `threads` | `H` | показывать потоки; сигнал потоку получает весь процесс |
| `details` | `Enter`, `l` | пути, командная строка, порты и открытые файлы; чужие процессы система не раскрывает |
| `help` | `?`, `F1` | список клавиш |
| `quit` | `q`, `F10`, `Ctrl+C` | выход |

## Настройки

| Ключ | Что делает | По умолчанию |
|---|---|---|
| `command` | имя команды shell; `""` — не заводить | `"mon"` |
| `interval_ms` | период обновления, от 250 | `1500` |
| `panels` | панели и их порядок: `cpu`, `memory`, `system`, `network`, `disks` | все |
| `columns` | колонки: `pid`, `user`, `nice`, `threads`, `memory`, `state`, `cpu`, `mem`, `time`, `command` | все |
| `sort` | колонка сортировки | `"cpu"` |
| `tree` | сразу деревом | `false` |
| `threads` | сразу показывать потоки | `false` |
| `signals` | сигналы меню: `HUP INT QUIT ABRT KILL USR1 USR2 PIPE TERM CONT STOP TSTP` | `TERM KILL INT HUP QUIT STOP CONT USR1 USR2` |
| `confirm` | спрашивать перед сигналом | `true` |
| `cpu_columns` | ядер в строке, `0` — по ширине | `0` |
| `bar_full`, `bar_empty` | знаки полос | `"|"`, `" "` |
| `branch` | знак ветки дерева | `"└ "` |
| `keys` | клавиши действий; формат как в `view.lua` | таблица выше |
| `colors` | параметры SGR: `bar_low`, `bar_middle`, `bar_high`, `header`, `label`, `message`, `muted`, `selected`, `tagged` | цвета скина |

### Надписи и размеры

Таблицы `labels` и `sizes` меняются по ключам: указывайте только нужное.

| `labels` | Что подписывает |
|---|---|
| `cpu_total`, `ram`, `swap`, `load`, `net`, `disk`, `root`, `battery` | панели |
| `pid`, `user`, `nice`, `threads`, `memory`, `state`, `cpu`, `mem`, `time`, `command` | заголовки колонок |
| `up`, `down`, `read`, `write` | знаки скоростей сети и диска |
| `ascending`, `descending` | стрелка сортировки |
| `hint` | своя нижняя подсказка; `""` — встроенная |

| `sizes` | Что задаёт | По умолчанию |
|---|---|---|
| `pid`, `user`, `nice`, `threads`, `memory`, `state`, `cpu`, `mem`, `time` | ширина колонки | 7, 9, 3, 4, 7, 1, 5, 5, 8 |
| `core_width` | наименьшая ширина полосы ядра | 38 |
| `warn_percent`, `critical_percent` | с какой доли полоса меняет цвет | 50, 80 |
| `files` | сколько открытых файлов показывать в подробностях | 500 |

`sorts` — колонки, по которым по очереди переключает клавиша сортировки.

```lua
return {
  monitor = {
    interval_ms = 1000,
    panels = { "cpu", "memory", "system" },
    keys = { kill = { "d" } },
    colors = { selected = "30;45" },
    labels = { ram = "RAM", command = "Команда", descending = "v" },
    sizes = { user = 12, critical_percent = 90 },
    sorts = { "cpu", "memory" },
  },
}
```

## Расширение через `top.lua`

Если создать `~/.config/dimaster/top.lua`, монитор `dimaster top` загружает из него пользовательские хуки:

| Хук | Сигнатура и возврат | Назначение |
|---|---|---|
| `columns` | список или `fun(defaults) -> string[]` | переопределить или дополнить колонки таблицы |
| `filter` | `fun(proc) -> boolean` | вернуть `false`, чтобы скрыть процесс |
| `format` | `fun(proc, column, value) -> string?` | переопределить текст любой ячейки |
| `row_style` | `fun(proc) -> string?` | вернуть SGR-код строки (`"1;31"` — жирный красный) |
| `on_key` | `fun(key, proc) -> string?` | своя клавиша: вернуть действие (`"kill"`, `"pause"`, …) или `"message:текст"` |

Поля `proc`: `pid`, `parent`, `user`, `nice`, `threads`, `memory`, `cpu`, `mem`, `state`, `command`.

```lua
-- ~/.config/dimaster/top.lua
local top = {}

function top.filter(proc)
  return proc.user ~= "nobody"
end

function top.row_style(proc)
  if proc.cpu > 80 then return "1;31" end
end

function top.format(proc, col, val)
  if col == "command" and proc.threads > 10 then
    return val .. " (" .. proc.threads .. " thr)"
  end
end

function top.on_key(key, proc)
  if key == "c" and proc then
    return "message:PID=" .. proc.pid .. " CPU=" .. string.format("%.1f%%", proc.cpu)
  end
end

return top
```

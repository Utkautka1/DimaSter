# Встроенные команды

Работают в shell внутри окна DimaSter (zsh, bash, fish) без установки отдельных программ. Если команда с таким именем у вас уже есть, остаётся ваша. Из любого другого терминала то же доступно как `dimaster <подкоманда>`.

## Все команды

| Команда | Подкоманда | Что делает | Настройки |
|---|---|---|---|
| `j часть` | `jump` | переход в частую папку по части имени | [`native.jump`](lua/settings/project.md) |
| `del файл…` | `trash` | в корзину; `--list`, `--restore имя` | [`tools`](lua/settings/tools.md) |
| `unpack архив…` | `unpack` | распаковать в новую папку | [`tools`](lua/settings/tools.md) |
| `pack архив файл…` | `pack` | упаковать, формат по имени | [`tools`](lua/settings/tools.md) |
| `disks` | `disks` | свободное место на дисках | [`tools`](lua/settings/tools.md) |
| `usage [папка]` | `usage` | что занимает место | [`tools`](lua/settings/tools.md) |
| `processes [часть]` | `processes` | процессы по занятой памяти | [`tools`](lua/settings/tools.md) |
| `l [-a] [-l] [путь]` | `list` | список папки со значками | [`files`](lua/settings/files.md) |
| `show файл…` | `show` | код, Markdown, JSON с оформлением | [`files`](lua/settings/files.md) |
| `changes [аргументы]` | `changes` | читаемый `git diff` | [`files`](lua/settings/files.md) |
| `ff шаблон [папка]` | `find` | файлы по имени | [`files`](lua/settings/files.md) |
| `search шаблон [где]` | `search` | текст в файлах | [`files`](lua/settings/files.md) |
| `tree [папка]` | `tree` | дерево папок | [`files`](lua/settings/files.md) |
| `examples [команда]` | `examples` | примеры команд и поиск по ним | [`files.pages`](lua/settings/examples.md) |
| `mon` | `top` | монитор системы и процессов | [`monitor`](lua/settings/monitor.md) |
| `Ctrl+Shift+R` | — | команды проекта | [`project`](lua/settings/project.md) |

## Повседневные задачи

**Удалить без риска и вернуть:**

```sh
del отчёт.txt
del --list
del --restore отчёт.txt
```

**Найти, куда ушло место:**

```sh
disks
usage ~
usage ~/Downloads
```

**Разобраться в чужом проекте:**

```sh
tree
show README.md
search TODO src
ff config
```

Затем `Ctrl+Shift+R` покажет, как проект собирать и тестировать.

**Посмотреть изменения перед коммитом:**

```sh
changes
changes --staged
changes старый.txt новый.txt
```

**Архивы:**

```sh
pack копия.tar.zst src README.md
unpack копия.tar.zst
```

## Чего эти команды не делают

- `rm`, `ls`, `cat`, `git diff` не меняются.
- Это упрощённые замены: без `.gitignore` в поиске, без интерактивного монитора и файлового менеджера, без сравнения по синтаксису.
- `unpack` и `pack` вызывают `tar`, `unzip`, `zip`, `7z`; они должны быть установлены.
- `disks`, `processes` читают `/proc`, то есть работают только в Linux.

## Настроить

Все имена, значки, цвета, форматы и пределы меняются в `~/.config/dimaster/local.lua`:

```lua
return {
  native = { jump = "z" },
  tools = { trash = "rmt", rows = 30, bar_full = "#", bar_empty = "." },
  files = {
    list = "ll",
    hidden = true,
    symbols = { bullet = "- ", branch = "+ " },
    styles = { directory = "1;36" },
  },
  project = { npm = "pnpm run" },
}
```

Пустое имя (`tree = ""`) отключает команду. Новые окна берут изменения сразу; в открытом shell остаются прежние функции.

## Если команда не найдена

1. Откройте новое окно DimaSter: функции заводятся при запуске shell.
2. Проверьте, что включена интеграция: `smart.integration = true`.
3. Выполните в окне `echo $DIMASTER_BIN; type disks l j`.

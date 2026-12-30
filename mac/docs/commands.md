# Встроенные команды

DimaSter содержит встроенные консольные утилиты, которые работают внутри shell (zsh, bash, fish) без установки отдельных пакетов и доступны снаружи как `dimaster <подкоманда>`. Если в вашем `$PATH` уже есть своя команда с тем же именем, приоритет остаётся за вашей командой.

---

## Содержание

1. [Полный список команд](#полный-список-команд)
2. [Повседневные сценарии](#повседневные-сценарии)
3. [Ограничения и совместимость](#ограничения-и-совместимость)
4. [Настройка имён и оформления в Lua](#настройка-имён-и-оформления-в-lua)
5. [Диагностика: «команда не найдена»](#диагностика-команда-не-найдена)

---

## Полный список команд

| Команда в shell | CLI-подкоманда | Что делает | Справочник настроек |
|---|---|---|---|
| `j <часть>` | `jump` | Переход в частую папку по части имени | [`native.jump`](lua/settings/project.md) |
| `del <файл…>` | `trash` | Безопасное удаление в корзину; `--list`, `--restore <имя>` | [`tools`](lua/settings/tools.md) |
| `unpack <архив…>` | `unpack` | Распаковать архив в новую папку | [`tools`](lua/settings/tools.md) |
| `pack <архив> <файл…>` | `pack` | Упаковать файлы (формат по расширению) | [`tools`](lua/settings/tools.md) |
| `disks` | `disks` | Показать свободное место на смонтированных дисках | [`tools`](lua/settings/tools.md) |
| `usage [папка]` | `usage` | Показать, какие файлы/папки занимают больше всего места | [`tools`](lua/settings/tools.md) |
| `processes [фильтр]` | `processes` | Топ процессов по занятой памяти и CPU | [`tools`](lua/settings/tools.md) |
| `l [-a] [-l] [путь]` | `list` | Список файлов со значками и правами | [`files`](lua/settings/files.md) |
| `show <файл…>` | `show` | Просмотр кода, Markdown, JSON с подсветкой | [`files`](lua/settings/files.md) |
| `changes [арг]` | `changes` | Читаемый `git diff` с нумерацией строк | [`files`](lua/settings/files.md) |
| `ff <шаблон> [папка]` | `find` | Быстрый поиск файлов по имени | [`files`](lua/settings/files.md) |
| `search <шаблон> [где]` | `search` | Поиск текста внутри файлов | [`files`](lua/settings/files.md) |
| `tree [папка]` | `tree` | Дерево каталогов | [`files`](lua/settings/files.md) |
| `examples [команда]` | `examples` | Встроенная шпаргалка с примерами команд | [`files.pages`](lua/settings/examples.md) |
| `mon` | `top` | Интерактивный системный монитор | [`monitor`](lua/settings/monitor.md) |
| — | `prompt [init zsh\|bash\|fish]` | Нативное приглашение командной строки (замена `starship`) с Lua-конфигом `ui/prompt.lua` и фоллбэком на `ui/starship.toml` | [`ui/prompt.lua`](lua/ui/prompt.md) |
| `Ctrl+R` | `history [search\|record\|import\|stats\|init]` | Нативная история команд (аналог `atuin`): SQLite, `Search`/`Inspect`/`Output`, импорт из Atuin и `zsh_history` | [`ui/history.lua`](lua/ui/history.md) |
| `Ctrl+Shift+R` | — | Быстрое меню команд проекта (Cargo, Make, npm, Python, …) | [`project`](lua/settings/project.md) |

---

## Повседневные сценарии

**Удалить без риска и восстановить из корзины:**

```sh
del отчёт.txt
del --list
del --restore отчёт.txt
```

**Найти, куда ушло место на диске:**

```sh
disks
usage ~
usage ~/Downloads
```

**Быстро сориентироваться в новом репозитории:**

```sh
tree
show README.md
search TODO src
ff config
```

Затем нажмите `Ctrl+Shift+R` — откроется меню с командами сборки и тестирования для найденного проекта.

**Посмотреть изменения перед коммитом:**

```sh
changes
changes --staged
changes старый.txt новый.txt
```

**Упаковка и распаковка архивов:**

```sh
pack копия.tar.zst src README.md
unpack копия.tar.zst
```

---

## Ограничения и совместимость

- Системные утилиты `rm`, `ls`, `cat`, `git diff` не подменяются и не удаляются.
- Встроенные команды — это быстрые облегчённые инструменты (без учёта `.gitignore` в `search`, без полноценного интерактивного файлового менеджера).
- `pack` и `unpack` используют системные архиваторы `tar`, `unzip`, `zip`, `7z` — нужный архиватор должен быть установлен в системе.
- `disks` и `processes` читают данные из `/proc` и работают только в Linux.

---

## Настройка имён и оформления в Lua

Любую команду можно переименовать или отключить (задав пустую строку `""`), а также поменять символы, цвета ANSI и лимиты строк в `~/.config/dimaster/local.lua`:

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

Пустое имя (`tree = ""`) полностью отключает обёртку в shell. Новые окна подхватывают изменения сразу; в уже открытой сессии shell сохраняются функции, созданные при её старте.

---

## Диагностика: «команда не найдена»

1. Откройте новое окно DimaSter — shell-функции регистрируются при инициализации нового PTY.
2. Убедитесь, что в конфиге не отключена интеграция: `smart = { integration = true }`.
3. Выполните в окне проверку окружения:

```sh
echo "$DIMASTER_BIN"
type disks l j
```

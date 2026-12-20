# Нативная история команд (`ui/history.lua`)

Файл `~/.config/dimaster/ui/history.lua` даёт полный контроль над `dimaster history` (нативный аналог `atuin`): отключение целиком, режим только чтения, фильтр приватных команд, выбор экранов, путь к SQLite-базе и цвета активной темы.

## Полное отключение

```lua
return {
    enabled = false,
}
```

## Полная настройка

```lua
return function(theme)
    return {
        enabled = true,
        record_enabled = true,     -- false: только просмотр, без записи новых команд
        capture_output = true,     -- автоматически сохранять вывод команд из PTY DimaSter (без демона)
        inspect_enabled = true,    -- экран Inspect (Ctrl+O)
        output_enabled = true,     -- экран Output (Enter внутри Inspect)
        title = "DimaSter History",
        list_order = "bottom_up",  -- bottom_up (снизу вверх, по умолчанию) | top_down (сверху вниз)
        arrows_edit = true,        -- true: ←/→ вставляют выбранную команду как Tab; false: двигают курсор
        up_arrow = true,           -- true: стрелка ↑ открывает историю (в `dimaster history init`)
        filter_mode = "global",    -- global | host | session | directory
        search_mode = "full",      -- full | prefix | fuzzy
        max_results = 500,
        max_inspect_rows = 200,
        stats_top_limit = 20,
        list_page_step = 10,
        output_page_step = 15,
        max_output_bytes = 262144,
        show_duration = true,
        show_time = true,
        show_numbers = true,       -- нумерация 1–9 слева
        texts = {                  -- любые строки интерфейса
            search_hint = "<esc>: exit  <tab>: edit  <enter>: run",
            inspect_hint = "<enter>: output  <tab>: edit  <esc>: search",
            output_hint = "<esc>: back  <up/down>: scroll",
            selected_title = "Selected run",
            output_title = "Output",
            copied_notice = "Copied command",
            deleted_notice = "Deleted entry",
        },
        box_chars = {              -- любые символы рамок
            top_left = "╭", top_right = "╮",
            bottom_left = "╰", bottom_right = "╯",
            horizontal = "─", vertical = "│",
        },
        db_path = nil,             -- свой путь к SQLite-базе (по умолчанию ~/.local/share/dimaster/history.db)
        ignore_commands = {        -- подстроки команд, которые не попадают в историю
            "SECRET",
            "TOKEN=",
        },
        accent_fg = theme.ansi[6],
        muted_fg = theme.ansi[9],
        ok_fg = theme.ansi[3],
        err_fg = theme.ansi[2],
        time_fg = theme.ansi[5],
        select_bg = theme.ansi[1],
    }
end
```

## Клавиши (Atuin-совместимые)

| Клавиша | Действие |
|---|---|
| `↑` / `↓`, `Ctrl+P` / `Ctrl+N`, `PgUp` / `PgDn` | Навигация по списку |
| `Alt+1` .. `Alt+9` | Мгновенно выбрать и выполнить строку 1–9 |
| `←` / `→`, `Home` / `End`, `Ctrl+A` / `Ctrl+E`, `Ctrl+B` / `Ctrl+F` | Перемещение курсора в строке поиска |
| `Ctrl+W` / `Alt+Backspace`, `Ctrl+U`, `Ctrl+K`, `Delete` | Удаление слова / до начала / до конца / вперёд |
| `Ctrl+R` | Переключить фильтр: `GLOBAL` → `HOST` → `SESSION` → `DIRECTORY` |
| `Ctrl+S` | Переключить режим поиска: `FULL` → `PREFIX` → `FUZZY` |
| `Ctrl+O` | Открыть / закрыть `Inspect` (`[r] Runs`, `[s] Session`, `[t] Stats`) |
| `Ctrl+Y` | Копировать выбранную команду в буфер (OSC 52) |
| `Ctrl+D` | Удалить выбранную запись из базы |
| `Tab` / `Enter` | Вставить в строку ввода / выполнить сразу (в `Inspect` — открыть `Output`) |
| `Esc`, `Ctrl+C`, `Ctrl+G` | Назад / выход |

## Очистка дубликатов

```sh
dimaster history dedupe
```

Удаляет дубликаты от `zsh-import` и нормализует `host:user` → `user@host`.

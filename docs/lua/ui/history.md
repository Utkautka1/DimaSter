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
        inspect_enabled = true,    -- экран Inspect (Ctrl+O)
        output_enabled = true,     -- экран Output (Enter внутри Inspect)
        title = "DimaSter History",
        list_order = "bottom_up",  -- bottom_up (снизу вверх, по умолчанию) | top_down (сверху вниз)
        filter_mode = "global",    -- global | host | session | directory
        max_results = 500,
        max_output_bytes = 262144,
        show_duration = true,
        show_time = true,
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

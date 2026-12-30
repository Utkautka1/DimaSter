# Нативное приглашение (`ui/prompt.lua`)

Файл `~/.config/dimaster/ui/prompt.lua` даёт полный контроль над `dimaster prompt` (замена `starship`), вплоть до полного отключения и собственной функции отрисовки. Если файла нет, используется фоллбэк `ui/starship.toml`.

## Полное отключение

```lua
return {
    enabled = false,
}
```

## Полная настройка в цветах темы

```lua
return function(theme)
    return {
        enabled = true,
        add_newline = true,     -- пустая строка перед промптом
        line_break = true,      -- перенос перед символом ➜
        format = "$username$directory$git_branch$git_status$rust$python$nodejs$cmd_duration$status$time\n$character",
        left_cap = "",
        right_cap = "",
        separator = " ",        -- разделитель между пилюлями
        username_show_always = true,
        cmd_duration_min_ms = 2000,
        username = { bg = theme.ansi[6], fg = theme.bg, bold = true, symbol = " " },
        directory = {
            bg = theme.ansi[1],
            fg = theme.fg,
            truncation_length = 3,
            truncation_symbol = "…/",
            substitutions = { Downloads = "󱑢 " },
        },
        git_symbols = {
            modified = "!",
            untracked = "?",
            staged = "+",
            ahead = "⇡",
            behind = "⇣",
            diverged = "⇕",
        },
        languages = {
            rust = { enabled = true, detect_version = true },
            python = { enabled = true, detect_version = true },
        },
    }
end
```

## Собственная функция `render(ctx, theme)`

```lua
return {
    render = function(ctx, theme)
        return string.format("\n[%s %s %s]\n> ", ctx.user, ctx.cwd, ctx.time)
    end,
}
```

Доступные поля `ctx`: `cwd`, `user`, `exit_code`, `duration_ms`, `time`.

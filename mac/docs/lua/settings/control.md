# Полный контроль и отключение подсистем через Lua

В DimaSter любую встроенную подсистему можно гибко настроить или полностью отключить из Lua (`~/.config/dimaster/`). Глобальные ключи настроек удобнее всего писать в `local.lua` (самый сильный слой, его не перезаписывает мастер `dimaster --setup`), а настройки нативного приглашения и истории лежат в отдельных файлах `ui/prompt.lua` и `ui/history.lua`.

## Сводная таблица подсистем

| Подсистема | Файл / ключ Lua | Как отключить | Как кастомизировать | Подробнее |
|---|---|---|---|---|
| `dimaster prompt` (нативное приглашение) | `ui/prompt.lua` | `enabled = false` | Цвета темы, `format`, сегменты, или своя функция `render(ctx, theme)` | [ui/prompt.md](../ui/prompt.md) |
| `dimaster history` (нативная история команд) | `ui/history.lua` | `enabled = false` | `record_enabled`, `capture_output`, `ignore_commands`, `list_order`, `arrows_edit`, `filter_mode`, `db_path` | [ui/history.md](../ui/history.md) |
| `dimaster top` (монитор процессов) | `monitor.enabled` | `monitor = { enabled = false }` | Хуки в `tools/top.lua`, параметры опроса и отображения | [monitor.md](monitor.md) |
| `dimaster docker` (управление контейнерами) | `docker.enabled` | `docker = { enabled = false }` | Сценарии и оформление в `tools/docker.lua` | [docker.md](../docker.md) |
| `dimaster view` (просмотр таблиц и вывода) | `viewer.enabled`, `view_output.enabled` | `viewer = { enabled = false }`, `view_output = { enabled = false }` | Своё оформление в `tools/view.lua`, правила перехвата вывода в `view_output` | [view.md](../view.md), [view_output.md](view_output.md) |
| Встроенные файловые команды (`list`, `show`, `find`, `diff`) | `files.enabled` | `files = { enabled = false }` | Примеры команд (`files.pages`), хуки в `tools/tools.lua` | [files.md](files.md) |
| Встроенные системные утилиты (корзина, архивы, диски, процессы) | `tools.enabled` | `tools = { enabled = false }` | Хуки и поведение в `tools/tools.lua` | [tools.md](tools.md) |
| Меню команд проекта и переход по папкам | `project.enabled` | `project = { enabled = false }` | Списки команд, правила поиска корня проекта | [project.md](project.md) |
| Нативные подсказки и автодополнение (Tab, стрелки, алиасы) | `native.enabled` | `native = { enabled = false }` | Поведение Tab-меню, истории стрелками, сокращений и алиасов | [native.md](native.md) |
| Защита вставки (предупреждение об опасных командах) | `paste_guard.enabled` | `paste_guard = { enabled = false }` | Свои шаблоны опасных команд и правила подтверждения | [guard.md](guard.md) |
| Умные подсказки при ошибках и приветствие | `help.enabled` | `help = { enabled = false }` | Список исключений (`help.skip`), свои тексты советов | [help.md](help.md) |
| UI-оверлеи поверх терминала (строка статуса, виджеты, палитра) | `ui.enabled` | `ui = { enabled = false }` | `settings/ui.lua`, `ui/statusbar.lua`, `ui/draw.lua` | [ui.md](../interface/ui.md) |
| Специальные возможности (Accessibility) | `accessibility_enabled` | `accessibility_enabled = false` | Включение/выключение моста доступности | — |
| Рендерер | `renderer` | — (выбирается режим) | `renderer = "cpu"`, `"gpu"` или `"lua:<имя>"` (`renderers/<имя>.lua`) | [renderer.md](renderer.md) |

> **Примечание:** если задать `enabled = false` для `ui/prompt.lua` или `ui/history.lua`, соответствующие CLI-команды `dimaster prompt` и `dimaster history` отключаются целиком. Для тонкого контроля истории (например, оставить просмотр, но запретить запись) используйте отдельные флаги `record_enabled` и `capture_output`.

## Готовые пресеты

### 1. Минимальный режим (только чистый терминал)

Отключает оверлеи, подсказки, автодополнение, защиту вставки, встроенные утилиты, просмотрщики и мониторы. Подходит, если вы используете свои внешние инструменты (`zsh`/`tmux`/`htop`/`bat`).

```lua
-- ~/.config/dimaster/local.lua
return {
    renderer = "cpu",
    accessibility_enabled = false,
    ui = { enabled = false },
    native = { enabled = false },
    help = { enabled = false },
    paste_guard = { enabled = false },
    project = { enabled = false },
    files = { enabled = false },
    tools = { enabled = false },
    monitor = { enabled = false },
    docker = { enabled = false },
    viewer = { enabled = false },
    view_output = { enabled = false },
}
```

При необходимости отключите также приглашение и историю:

```lua
-- ~/.config/dimaster/ui/prompt.lua
return { enabled = false }
```

```lua
-- ~/.config/dimaster/ui/history.lua
return { enabled = false }
```

### 2. Режим приватности (без записи вывода и секретов)

Оставляет удобство интерфейса, но запрещает сохранение вывода команд, отключает запись новых команд в базу истории (или фильтрует чувствительные подстроки) и выключает автоматические подсказки.

```lua
-- ~/.config/dimaster/ui/history.lua
return {
    enabled = true,
    record_enabled = false,    -- только чтение существующей базы; поставьте true, чтобы писать с фильтром ниже
    capture_output = false,    -- не сохранять вывод команд из PTY
    arrows_edit = false,       -- ←/→ двигают курсор в поиске вместо вставки
    list_order = "bottom_up",
    ignore_commands = {
        "SECRET",
        "TOKEN=",
        "PASSWORD=",
        "API_KEY=",
        "export AWS_",
        "ssh-add",
    },
}
```

```lua
-- ~/.config/dimaster/local.lua
return {
    help = { enabled = false },
    view_output = { enabled = false },
    viewer = { enabled = false },
}
```

### 3. Режим «только своё» (полная замена встроенной логики на Lua)

Отключает встроенные меню, утилиты и оверлеи, оставляя управление рендерингом и приглашением вашим собственным Lua-модулям.

```lua
-- ~/.config/dimaster/local.lua
return {
    renderer = "lua:my_renderer", -- загружает ~/.config/dimaster/renderers/my_renderer.lua
    accessibility_enabled = false,
    ui = { enabled = false },
    native = { enabled = false },
    project = { enabled = false },
    files = { enabled = false },
    tools = { enabled = false },
    monitor = { enabled = false },
    docker = { enabled = false },
    viewer = { enabled = false },
    view_output = { enabled = false },
    help = { enabled = false },
    paste_guard = { enabled = false },
}
```

```lua
-- ~/.config/dimaster/ui/prompt.lua
return {
    enabled = true,
    render = function(ctx, theme)
        -- Полностью собственный формат приглашения:
        -- доступны ctx.cwd, ctx.user, ctx.exit_code, ctx.duration_ms, ctx.time
        local status = ctx.exit_code == 0 and "OK" or ("ERR:" .. tostring(ctx.exit_code))
        return string.format("\n%s %s [%s] %s\n> ", ctx.user, ctx.cwd, status, ctx.time)
    end,
}
```

## Применение изменений и аварийный сброс

- Большинство настроек из `local.lua` применяются автоматически при сохранении или по команде:
  ```sh
  dimaster ctl reload
  ```
- Если пользовательский Lua-рендерер (`renderer = "lua:<имя>"`) завершился с ошибкой, DimaSter автоматически откатывается на встроенный CPU-рендерер.
- Вручную сбросить рендерер на стандартный CPU можно через палитру команд (`Super+Shift+P` → **«Стандартный CPU-рендерер — сбросить Lua-настройки»**).

## Низкоуровневые параметры крейтов (с 2.2.0)

| Крейт | Параметр / API | По умолчанию | Назначение |
|---|---|---|---|
| `dimaster-render` | `Appearance.translucent_alpha` | `0.35` | Прозрачность полупрозрачных прямоугольников (`TRANSLUCENT`) в CPU-рендерере |
| `dimaster-font` | `FontSystem::set_colr_scale(f32)` | `0.92` | Масштаб векторных COLR-эмодзи (`0.5..=1.5`) |
| `dimaster-font` | `FontSystem::set_emoji_match(&str)` | `"Emoji"` | Шаблон поиска эмодзи-шрифта |
| `dimaster-image` | `set_ffmpeg_bin(&str)` / `ffmpeg_bin()` | `"ffmpeg"` | Путь к бинарнику `ffmpeg` для внешних форматов |
| `dimaster-grid` | `Terminal::set_tab_width(usize)` | `8` | Ширина позиции табуляции (`1..=32`) |
| `dimaster-grid` | `Terminal::set_word_chars(&str)` | `"_-./~:@%+#?=&"` | Символы, входящие в слово при выделении |
| `dimaster-grid` | `Terminal::set_notification_title(&str)` | `"DimaSter"` | Заголовок системных уведомлений OSC 9 |
| `dimaster-data` | `Options.default_table_name` | `"data"` | Имя таблицы по умолчанию, если у файла нет расширения/имени |
| `dimaster-data` | `Options.default_log_column` | `"line"` | Имя колонки для лог-файлов (`Format::Log`) |
| `dimaster-data` | `Limits.size_multiplier` | `4` | Множитель лимита размера загружаемого файла (`>= 1`) |
| `dimaster-i18n` | `set_fallback_language(&str)` | `"ru"` | Язык по умолчанию при пустой локали или `C`/`POSIX` |

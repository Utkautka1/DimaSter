# Lua в DimaSter

Всё, что настраивается и расширяется, пишется на Lua 5.4 (встроен в терминал). Каталог: `$XDG_CONFIG_HOME/dimaster`, обычно `~/.config/dimaster`.

**Новичку:** [С чего начать](start.md) · [**Полный справочник API**](api.md) · [Готовые рецепты](recipes.md) · [Команды и управление](cli.md) · [Встроенные команды shell](../commands.md)

| Файл в `~/.config/dimaster` | Справка |
|---|---|
| `init.lua`, `lib/layers.lua`, `lib/merge.lua` | [Слои и контекст](core/layers.md) |
| `local.lua`, `profiles/`, `hosts/` | [Профили и личные правки](core/profiles.md) |
| `settings/appearance.lua` | [Внешний вид](settings/appearance.md) |
| `settings/font.lua` | [Шрифт](settings/font.md) |
| `settings/window.lua` | [Окно](settings/window.md) |
| `settings/renderer.lua`, `settings/render_*.lua`, `renderers/*.lua` | [Рендерер и пользовательские Lua-рендереры](settings/renderer.md) |
| `settings/effects.lua` | [Анимации](settings/effects.md) |
| `settings/behavior.lua` | [Поведение, умная оболочка, окружение](settings/behavior.md) |
| все подсистемы (`local.lua`, `ui/*.lua`) | [Полный контроль и отключение подсистем](settings/control.md) |
| ключ `renderer` | [Рендер процессором или видеокартой](settings/renderer.md) |
| ключ `native` | [Меню по Tab, история стрелками, сокращения, алиасы](settings/native.md) |
| ключ `vim` | [Клавиши Vi-режима и перемещение по меню](settings/vim.md) |
| ключ `project` | [Команды проекта и переход по папкам](settings/project.md) |
| ключ `tools` | [Корзина, архивы, диски и процессы](settings/tools.md) |
| ключ `monitor` | [Монитор процессов](settings/monitor.md) |
| ключ `ui.palette` | [Палитра команд: разделы, пояснения, значки](settings/palette.md) |
| ключ `view_output` | [Вывод команды в просмотрщике](settings/view_output.md) |
| ключ `paste_guard` | [Защита вставки: опасные команды](settings/guard.md) |
| ключ `editing` | [Правка настроек из палитры, свои клавиши, применение при сохранении](settings/editing.md) |
| ключ `files` | [Список, чтение и сравнение файлов](settings/files.md) |
| `files.pages` | [Примеры команд](settings/examples.md) |
| ключ `help` | [Приветствие и советы при ошибке](settings/help.md) |
| ключ `tuning` | [Тайминги, клавиши подсказок, размеры списков](settings/tuning.md) |
| ключ `limits` | [Защитные пределы и размеры отрисовки](settings/limits.md) |
| `snippets` и списки SSH, Docker | [Списки](settings/lists.md) |
| `settings/keys.lua` | [Клавиши и действия](settings/keys.md) |
| `settings/ui.lua` (или `ui.lua`) | [Вид интерфейса](interface/ui.md) |
| `ui/draw.lua` (или `draw.lua`) | [Свободное рисование](interface/draw.md) |
| `ui/statusbar.lua` (или `statusbar.lua`) | [Строка статуса и виджеты](interface/statusbar.md) |
| `ui/prompt.lua` | [Нативное приглашение (замена starship)](ui/prompt.md) |
| `ui/history.lua` | [Нативная история команд (аналог atuin)](ui/history.md) |
| ключи `programs`, `bell` | [Программы и звонок](settings/programs.md) |
| ключ `cursor` | [Курсор](interface/cursor.md) |
| `Ctrl+Shift+K` | [Витрина скинов](themes/skins.md) |
| `themes/*.lua` | [Темы](themes/themes.md) |
| `lang/*.lua` | [Языки](lang/lang.md) |
| `plugins/*.lua` | [Плагины](plugins/plugins.md) |
| `tools/fetch.lua` (или `fetch.lua`) | [fetch](fetch/fetch.md) |
| `tools/view.lua` (или `view.lua`) | [Просмотр таблиц](view.md) |
| `tools/docker.lua` (или `docker.lua`) | [Контейнеры](docker.md) |

## Где что лежит

| Путь | Назначение | Перезаписывает мастер |
|---|---|---|
| `init.lua` | точка входа, возвращает таблицу настроек | да |
| `lib/layers.lua` | какие файлы и в каком порядке читаются | да |
| `lib/merge.lua` | как объединяются таблицы | да |
| `settings/appearance.lua` | тема, отступы, курсор | да |
| `settings/font.lua` | шрифт | да |
| `settings/window.lua` | окно | да |
| `settings/renderer.lua` | выбор рендерера (`cpu`/`gpu`/`lua:<имя>`), `fps_limit`, `smooth_scroll` | нет |
| `settings/render_pixels.lua` | цветовой формат, альфа-смешивание и `opacity` | нет |
| `settings/render_glyphs.lua` | сглаживание, лигатуры, цветные глифы и размер атласа | нет |
| `settings/render_images.lua` | фильтрация картинок и порядок слоёв | нет |
| `settings/render_damage.lua` | повреждённые полосы, перенос при прокрутке, кэш кадров | нет |
| `renderers/*.lua` | пользовательские модули рендереров | нет |
| `settings/effects.lua` | анимации | да |
| `settings/behavior.lua` | история, shell, мышь, буфер, сессии | да |
| `settings/keys.lua` | сочетания клавиш | да |
| `themes/<имя>.lua` | цветовые темы | только `imported.lua` |
| `profiles/...` | настройки по обстоятельствам | нет |
| `hosts/<имя машины>.lua` | настройки одной машины | нет |
| `settings/ui.lua` | вид интерфейса поверх терминала (с фоллбэком на `ui.lua`) | нет |
| `settings/binds.lua` | свои сочетания клавиш из меню | нет |
| `lang/<код>.lua` | свои переводы | нет |
| `local.lua` | ваши правки, самый сильный слой | нет |
| `plugins/*.lua` | плагины | нет |
| `styles/*.lua` | пользовательские стили витрины | нет |
| `tools/top.lua` | хуки монитора процессов `dimaster top` | нет |
| `tools/tools.lua` | хуки утилит `list`, `show`, `find`, `trash` | нет |
| `tools/fetch.lua` | оформление `dimaster fetch` | нет |
| `ui/statusbar.lua` | строка статуса | нет |
| `ui/draw.lua` | свободное рисование поверх терминала | нет |
| `ui/prompt.lua` | нативное приглашение `dimaster prompt` (замена `starship`) | нет |
| `ui/history.lua` | нативная история `dimaster history` (аналог `atuin`) | нет |
| `ui/starship.toml` | фоллбэк-настройки приглашения для `dimaster prompt` | нет |

Перед перезаписью изменённого файла мастер (`dimaster --setup`) кладёт копию в `backups/<время>/`, а прежние `*.bak*` и корневые файлы при обновлении переносятся в `backups/legacy/` и подпапки `settings/`, `ui/`, `tools/`. По умолчанию `dimaster --setup` создаёт только минимальный набор (`init.lua`, `local.lua`, `lib/`, `settings/*`); для всех шаблонов используйте `dimaster --setup --full`.

Изменения настроек, тем и плагинов применяются на лету. `tools/fetch.lua` читается при каждом запуске `dimaster fetch`.

Свои правки пишите в `local.lua`: так повторный запуск мастера их не затронет.

## Как складываются настройки

1. Слои читаются по порядку: `settings/*` → `settings/ui.lua` (или `ui.lua`) → `profiles/` → `hosts/` → `local.lua`; поверх — то, что ставят плагины через `dimaster.set`.
2. Таблицы с именованными ключами объединяются: `{ tuning = { multi_click = 300 } }` меняет один ключ.
3. Списки заменяются целиком (`help.skip`, `tuning.picker_skip`).
4. `keys` из всех слоёв складываются.

## Рецепты

```lua
-- profiles/desktop/gnome.lua: в GNOME нужна своя рамка
return { window = { decorations = "own" } }
```

```lua
-- hosts/laptop.lua: на ноутбуке крупнее и без эффектов
return { font = { size = 13 }, effects = { cursor_animation = false, smooth_scroll = false } }
```

```lua
-- local.lua: клавиши tmux одним нажатием
return {
  keys = {
    { key = "t", mods = "alt", action = "send:\2c" },     -- Ctrl+B, c
    { key = "arrowright", mods = "alt", action = "send:\2n" },
  },
}
```

## Ошибки и отладка

- Ошибка в настройках: действуют прежние, в заголовке окна «ошибка в init.lua», подробности в stderr.
- Ошибка пользовательского Lua-рендерера (`renderers/<имя>.lua`): выполняется автоматический безопасный откат на встроенный CPU-рендерер; вернуть стандартный режим вручную в любой момент можно через `Super+Shift+P` → **«Стандартный CPU-рендерер — сбросить Lua-настройки»** (действие `reset_default_cpu_renderer`, подробнее в [renderer.md](settings/renderer.md)).
- Подробный лог: `RUST_LOG=info dimaster`.
- Проверить, что окно видит: `dimaster ctl info`, `dimaster ctl reload`.
- Переменные окружения: `DIMASTER_PROFILE` (профиль), `DIMASTER_FONT` (шрифт, если не задан в настройках), `DIMASTER_TERM` (значение `TERM`).

## Чего пока нет по сравнению с Ghostty и kitty

| Область | Нет |
|---|---|
| Окна | вкладки и сплиты (не планировались по требованиям) |
| Текст | эмодзи-кластеры (режим 2027) |
| Клавиатура | глобальные сочетания и рассылка во все окна (`global:`, `all:`) |
| Картинки | z-index |
| Настройки | правила замены шрифта по диапазонам |
| Прочее | настройка кнопок мыши, режим 132 колонок; выпадающее окно делается средствами композитора |

# Профили, машины и `local.lua`

[← к оглавлению](../README.md)

Система слоёв позволяет держать общие настройки в `settings/*.lua`, автоматически подстраивать терминал под конкретный композитор, дисплейный сервер, SSH-сессию или хост, а личные правки хранить в `local.lua`, который никогда не перезаписывается мастером настройки (`dimaster --setup`).

---

## Содержание

1. [Порядок перекрытия профилей](#порядок-перекрытия-профилей)
2. [Типы профилей и когда они загружаются](#типы-профилей-и-когда-они-загружаются)
3. [Готовые рецепты профилей](#готовые-рецепты-профилей)
4. [Быстрый переключатель презентации и сброс](#быстрый-переключатель-презентации-и-сброс)
5. [Диагностика проблем](#диагностика-проблем)

---

## Порядок перекрытия профилей

Профили подключаются после `settings/*` и `settings/ui.lua`, но **до** `local.lua` (подробнее об алгоритме слияния см. [Слои и контекст](layers.md)):

```text
settings/* → settings/ui.lua → profiles/desktop/* → profiles/session/* → profiles/ssh → profiles/<DIMASTER_PROFILE> → hosts/<hostname> → local.lua
```

Каждый файл возвращает Lua-таблицу с теми же ключами, что и основные настройки (`font`, `window`, `renderer`, `effects`, `keys`, `theme`, `ui` и т. д.). Отсутствующие файлы пропускаются без ошибок.

---

## Типы профилей и когда они загружаются

| Путь файла в `~/.config/dimaster/` | Условие загрузки | Типичное применение |
|---|---|---|
| `profiles/desktop/<окружение>.lua` | Значение `dimaster.desktop` (в нижнем регистре, из `XDG_CURRENT_DESKTOP`: `hyprland`, `gnome`, `kde`, `sway`, `niri`, `i3`) | Скрыть заголовок в тайлинговом композиторе, включить `system`-рамку в GNOME/KDE, настроить `window.blur` |
| `profiles/session/<сессия>.lua` | `dimaster.session`: `"wayland"` или `"x11"` | Задать `render_pixels.color_format = "xrgb8888"` на X11 без композитора или свой `fps_limit` |
| `profiles/ssh.lua` | `dimaster.ssh == true` (определяется по `SSH_CONNECTION`/`SSH_TTY`) | Отключить анимации, уменьшить трафик перерисовки |
| `profiles/<имя>.lua` | Переменная окружения `DIMASTER_PROFILE=<имя>` при запуске | Временные режимы: презентация, ночная работа, отладка рендера |
| `hosts/<имя машины>.lua` | Имя хоста (`cat /proc/sys/kernel/hostname`), приведённое к `[a-z0-9_-]` | Разный кегль шрифта и `atlas_size` на ноутбуке и десктопе с 4K-монитором |
| `local.lua` | Загружается всегда последним; мастером не перезаписывается | Личные постоянные настройки поверх всех остальных слоёв |

---

## Готовые рецепты профилей

### 1. Профиль для SSH (`profiles/ssh.lua`)

Убирает анимации и ограничивает частоту кадров, чтобы не нагружать канал и процессор:

```lua
-- profiles/ssh.lua
return {
  effects = { cursor_animation = false, smooth_scroll = false },
  renderer = { fps_limit = 60, smooth_scroll = false },
}
```

### 2. Профиль для презентаций (`profiles/presentation.lua`)

Запуск: `DIMASTER_PROFILE=presentation dimaster`. Крупный шрифт, полностью непрозрачный фон, скрытая строка статуса:

```lua
-- profiles/presentation.lua, запуск: DIMASTER_PROFILE=presentation dimaster
return {
  font = { size = 18 },
  window = { opacity = 1.0 },
  widgets = { statusbar = false },
}
```

### 3. Профиль для X11-сессии без композитора (`profiles/session/x11.lua`)

```lua
-- profiles/session/x11.lua
return {
  render_pixels = { color_format = "xrgb8888", opacity = 1.0 },
  window = { opacity = 1.0, decorations = "system" },
}
```

### 4. Профиль конкретного ноутбука (`hosts/laptop.lua`)

```lua
-- hosts/laptop.lua (имя из cat /proc/sys/kernel/hostname)
return {
  font = { size = 13 },
  renderer = { active = "cpu", fps_limit = 60 },
  render_damage = { enabled = true, scroll_copy = true, frame_cache = true },
}
```

---

## Быстрый переключатель презентации и сброс

- Действие **`presentation`** (`Ctrl+Shift+Z` по умолчанию) включает крупный презентационный вид на лету без редактирования профилей и без перезапуска.
- Если в профиле подключён сбойный рендерер или перегружены настройки вывода, нажмите **`Super+Shift+P`** → **«Стандартный CPU-рендерер — сбросить Lua-настройки»**.

---

## Диагностика проблем

| Симптом | Причина | Решение |
|---|---|---|
| Файл `hosts/<имя>.lua` не читается | Имя содержит заглавные буквы или точки, не совпадающие с санитизированным hostname. | Проверьте `cat /proc/sys/kernel/hostname` и приведите имя файла к строчным буквам, цифрам, `-` и `_`. |
| Настройка из `profiles/*.lua` не действует | Её перекрывает `local.lua` (самый сильный слой). | Проверьте, не задан ли тот же ключ в `local.lua`. |
| Настройки `profiles/desktop/*.lua` не подхватились | Переменная `XDG_CURRENT_DESKTOP` не задана или имеет составное значение. | Проверьте `dimaster.desktop` через `dimaster ctl lua 'return dimaster.desktop'`. |

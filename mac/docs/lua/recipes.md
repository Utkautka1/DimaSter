# Готовые рецепты

[← к оглавлению](README.md)

Каждый пример можно вставить в `local.lua`.

## Ночная и дневная тема

```lua
local hour = tonumber(os.date("%H"))
return { theme = (hour >= 20 or hour < 8) and "catppuccin-mocha" or "gruvbox-dark" }
```

Условие проверяется при загрузке и перезагрузке настроек, а не по таймеру.

## Спокойный режим: без анимаций и прозрачности

```lua
return {
  window = { opacity = 1.0, blur = false },
  effects = { cursor_animation = false, smooth_scroll = false, cursor_trail = false },
  cursor = { shape = "block", pulse = false },
}
```

## На сервере по SSH крупнее и без украшений

```lua
return { font = { size = dimaster.ssh and 13 or 11 }, widgets = { statusbar = not dimaster.ssh } }
```

## Привычные клавиши tmux одним нажатием

```lua
return {
  keys = {
    { key = "alt+t", action = "text:\\x02c" },
    { key = "alt+arrowright", action = "text:\\x02n" },
    { key = "alt+arrowleft", action = "text:\\x02p" },
  },
}
```

## «Лидер» для своих команд

```lua
return {
  keys = {
    { key = "ctrl+a>g", action = "text:git status\\n" },
    { key = "ctrl+a>l", action = "text:git log --oneline -15\\n" },
    { key = "ctrl+a>ctrl+a", action = "text:\\x01" },
  },
}
```

## Режим прокрутки без модификаторов

```lua
return {
  keys = {
    { key = "ctrl+shift+r", action = "activate_key_table:scroll" },
    { table = "scroll", key = "k", action = "scroll_page_up" },
    { table = "scroll", key = "j", action = "scroll_page_down" },
    { table = "scroll", key = "escape", action = "deactivate_key_table" },
    { table = "scroll", key = "catch_all", action = "ignore" },
  },
}
```

## Запретить программам менять вид терминала

```lua
return {
  programs = { title = false, colors = false, cursor_shape = false, pointer_shape = false },
  clipboard_write = false,
  bell = { flash = false, attention = false },
}
```

## Без подсказок и советов: «голый» терминал

```lua
return {
  smart = { autosuggest = false, syntax_highlight = false, autopair = false, startup_fetch = false },
  help = { enabled = false, welcome = {} },
}
```

## Принимать подсказку только с Ctrl

```lua
-- обычная → остаётся программе
return { tuning = { suggest_line = { "ctrl+right" }, suggest_word = { "alt+right" } } }
```

## Копировать из программ большие куски

```lua
-- по умолчанию OSC 52 ограничен 1 МБ; больший лимит доверяет программе больше
return { limits = { clipboard_bytes = 8 * 1024 * 1024 } }
```

## Ограничить FPS и отключить прозрачность на X11

```lua
return {
  renderer = { active = "cpu", fps_limit = 60, smooth_scroll = false },
  render_pixels = { color_format = "xrgb8888", opacity = 1.0 },
  render_damage = { enabled = true, scroll_copy = true, frame_cache = true },
}
```

## Пиксель-арт и резкий текст без сглаживания

```lua
return {
  render_glyphs = { antialiasing = false, ligatures = false, color_glyphs = true, atlas_size = 1024 },
  render_images = { filtering = "nearest", layer_order = "under_text" },
}
```

## Включить пользовательский Lua-рендерер (`renderers/minimal.lua`)

Подробнее об API (`fb:clear`, `fb:draw_all_quads`, `fb:blend_rect`, `fb:draw_images`, `fb:draw_overlay`) и сбросе через `Super+Shift+P` см. на странице [Рендерер](settings/renderer.md#api-пользовательского-lua-рендерера-rendererslua).

```lua
return {
  renderer = {
    active = "lua:minimal",
    custom_renderer = "minimal",
  },
}
```

## Беречь батарею

```lua
return {
  effects = { cursor_animation = false, smooth_scroll = false, cursor_trail = false },
  limits = { animation_frame_ms = 33, min_wake_ms = 33 },
}
```

## Свои сокращения и алиасы для всех shell

```lua
return {
  native = {
    abbreviations = { gs = "git status", gp = "git push", dc = "docker compose" },
    aliases = { ll = "ls -la", g = "git" },
  },
  env = { EDITOR = "nvim" },
}
```

## Оставить Atuin и fzf-tab главными

```lua
return { native = { history_search = false, complete = false } }
```

## Крупные элементы для большого экрана

```lua
return {
  limits = { scrollbar_thumb_px = 32, progress_px = 6, minimap_row_px = 3, glow_px = 7 },
}
```

# Окно

[← к оглавлению](../README.md)

| Ключ | Тип и значения | По умолчанию |
|---|---|---|
| `decorations` | `"auto"`, `"own"`, `"system"`, `"none"` | `"auto"` |
| `tiling` | композиторы, где `auto` обходится без полосы (по `XDG_CURRENT_DESKTOP` и переменным hyprland, niri, sway, i3); список заменяется целиком | `hyprland`, `niri`, `sway`, `i3`, `river`, `bspwm`, `dwm`, `qtile`, `awesome`, `xmonad` |
| `opacity` | 0.0–1.0; прозрачность фона окна (работает в CPU и GPU) | `0.65` |
| `blur` | просить композитор размыть фон | `true` |
| `background_image` | путь, понимает `~/` | нет |
| `background_dir` | каталог: случайный фон из него | нет |
| `background_opacity` | заметность картинки, 0.0–1.0 | `0.3` |
| `columns`, `rows` | начальный размер в ячейках (нужны оба), 10–1000 | нет |
| `shader` | WGSL-шейдер пост-обработки кадра (`renderer = "gpu"`): путь к `.wgsl` (включая `~/` и относительный к `~/.config/dimaster/`) или встроенный код WGSL | нет |
| `shader_bg` | фоновый процедурный WGSL-шейдер позади текста (`renderer = "gpu"`): путь или код | нет |
| `shader_animate` | принудительно обновлять uniform `time` (~60 fps), даже если в коде не используется `params.time` | `false` |

Границы прозрачности и размера окна меняются в [`limits`](limits.md): `opacity_min_percent`, `opacity_max_percent`, `window_cells_max`. Ширина зоны захвата края — [`tuning.resize_edge`](tuning.md).

`blur` зависит от композитора; в Hyprland размытие задаётся его правилами. Тайловые композиторы игнорируют `columns` и `rows`.

С рендером по умолчанию (`renderer = "cpu"`) `opacity` действует и на Wayland (`wl_shm` `ARGB8888`), и на X11 (через 32-битный ARGB visual, при наличии композитора — picom, KWin, Mutter и т. п.). Итоговая непрозрачность окна равна произведению `window.opacity * render_pixels.opacity`, а установка `render_pixels.color_format = "xrgb8888"` принудительно делает фон непрозрачным (`0xff`). Декорации `"system"` управляются через `_MOTIF_WM_HINTS` на X11 и протокол композитора на Wayland (`"own"` рисует собственную полосу заголовка без системной рамки).

Все параметры формата пикселей, альфа-смешивания, сглаживания и пользовательских Lua-рендереров подробно описаны на странице [Рендерер](renderer.md).

## Свой класс окна и выпадающий терминал

`dimaster --class имя` задаёт app_id (WM_CLASS) вместо `dimaster`; размер такого окна решает композитор. Пример для Hyprland с конфигом на Lua:

```lua
hl.window_rule({ name = "dimaster-dropdown", match = { class = "^dimaster-dropdown$" },
  workspace = "special:dimaster", float = true, size = "monitor_w*0.7 monitor_h*0.6", center = true })

hl.bind("SUPER + SHIFT + Return", function()
  if hl.get_window("class:dimaster-dropdown") then
    hl.dispatch(hl.dsp.workspace.toggle_special("dimaster"))
  else
    hl.exec_cmd("dimaster --class dimaster-dropdown")
  end
end)
```

## Стекло и фоновая картинка

```lua
return { renderer = "cpu", window = { opacity = 0.7, blur = true } }
```

```lua
return {
  window = {
    background_dir = "~/Pictures/walls",   -- случайная картинка из папки
    background_opacity = 0.25,
    opacity = 1.0,
  },
}
```

## Рамка окна

| `decorations` | Что видно |
|---|---|
| `"auto"` | по сеансу (по умолчанию), см. ниже |
| `"none"` | только содержимое: удобно в тайловых композиторах |
| `"own"` | своя полоса заголовка с кнопками; вид — `ui.title` |
| `"system"` | рамка композитора |

```lua
return { window = { decorations = "own", columns = 120, rows = 35 } }
```

Закрытие с подтверждением:

```lua
return { confirm_close = true }
```

## Полоса окна

![Полоса окна в восьми стилях](../../../assets/screenshots/titlebars.webp)

`auto` определяет сеанс: в тайловом композиторе из `tiling` полосы нет, иначе рисуется своя. За неё окно перетаскивается, за края меняется размер. У каждого стиля свой вид кнопок. `settings/window.lua`, созданный прежней версией с `decorations = "none"`, переводится на `"auto"` сам при первом запуске; прежний файл остаётся в `backups/before-auto-frame/`.

Значки и оформление настраиваются в `ui.title`: см. [интерфейс](../interface/ui.md#кнопки-окна).

## Пользовательские WGSL-шейдеры (`renderer = "gpu"`)

Шейдеры `shader` (пост-обработка готового кадра) и `shader_bg` (процедурный фон позади текста) проверяются через `naga` при загрузке и перезагрузке. При `renderer = "cpu"` они безопасно пропускаются.

В `@group(0)` автоматически доступны uniform `params: ShaderParams` (`resolution: vec2<f32>`, `time: f32`, `opacity: f32`, `background: vec4<f32>`), вершина `VsOut` (`@location(0) uv: vec2<f32>`), а в `shader` — текстура кадра `screen_tex: texture_2d<f32>` и `screen_samp: sampler`.

```lua
-- ~/.config/dimaster/init.lua
return {
  renderer = "gpu",
  window = {
    shader = "shaders/crt.wgsl",
    shader_bg = [[
      @fragment
      fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
        let wave = 0.5 + 0.5 * sin(params.time + in.uv.x * 6.0);
        return vec4<f32>(params.background.rgb * (0.85 + 0.15 * wave), params.opacity);
      }
    ]],
  },
}
```

## Настройки macOS (`macos.*`)

В порте для macOS (`mac/`) доступны дополнительные параметры в таблице `macos`. На Linux они безопасно игнорируются. Подробнее об архитектуре, сборке и упаковке `.app`/`.dmg` — на странице [DimaSter на macOS](../../macos.md).

| Ключ | Тип и значения | По умолчанию | Описание |
|---|---|---|---|
| `macos.titlebar_style` | `"normal"`, `"transparent"`, `"hidden"` | `"normal"` | Стиль системной полосы заголовка |
| `macos.option_as_alt` | `"none"`, `"left"`, `"right"`, `"both"` | `"both"` | Обрабатывать `Option` (`⌥`) как `Alt`/`Meta` |
| `macos.window_shadow` | `boolean` | `true` | Системная тень вокруг окна |
| `macos.fullscreen_mode` | `"native"`, `"simple"` | `"native"` | Нативный Space macOS или простой fullscreen |
| `macos.hide_when_typing` | `boolean` | `false` | Скрывать указатель мыши при вводе |
| `macos.secure_input` | `boolean` | `false` | Включать Secure Event Input при фокусе |
| `macos.quit_when_last_window_closed` | `boolean` | `true` | Выходить при закрытии последнего окна |
| `macos.background_blur` | `integer` (`0`–`100`) | `0` | Размытие фона окна через `NSVisualEffectView` |
| `macos.dock_badge` | `string \| nil` | `nil` | Текст бейджа на иконке в Dock |

```lua
-- ~/.config/dimaster/local.lua
return {
  macos = {
    titlebar_style = "transparent",
    option_as_alt = "left",
    background_blur = 20,
    fullscreen_mode = "native",
  },
}
```

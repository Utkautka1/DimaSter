# Окно

[← к оглавлению](../README.md)

| Ключ | Тип и значения | По умолчанию |
|---|---|---|
| `decorations` | `"auto"`, `"own"`, `"system"`, `"none"` | `"auto"` |
| `tiling` | композиторы, где `auto` обходится без полосы (по `XDG_CURRENT_DESKTOP` и переменным hyprland, niri, sway, i3); список заменяется целиком | `hyprland`, `niri`, `sway`, `i3`, `river`, `bspwm`, `dwm`, `qtile`, `awesome`, `xmonad` |
| `opacity` | 0.0–1.0; только при `renderer = "gpu"` | `0.65` |
| `blur` | просить композитор размыть фон | `true` |
| `background_image` | путь, понимает `~/` | нет |
| `background_dir` | каталог: случайный фон из него | нет |
| `background_opacity` | заметность картинки, 0.0–1.0 | `0.3` |
| `columns`, `rows` | начальный размер в ячейках (нужны оба), 10–1000 | нет |

Границы прозрачности и размера окна меняются в [`limits`](limits.md): `opacity_min_percent`, `opacity_max_percent`, `window_cells_max`. Ширина зоны захвата края — [`tuning.resize_edge`](tuning.md).

`blur` зависит от композитора; в Hyprland размытие задаётся его правилами. Тайловые композиторы игнорируют `columns` и `rows`.

С рендером по умолчанию (`renderer = "cpu"`) `opacity` и `blur` действуют на Wayland. На X11 в этом режиме окно непрозрачно: для стекла включите [`renderer = "gpu"`](behavior.md#рендер).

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
return { renderer = "gpu", window = { opacity = 0.7, blur = true } }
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

![Полоса окна в восьми стилях](../../../assets/screenshots/titlebars.png)

`auto` определяет сеанс: в тайловом композиторе из `tiling` полосы нет, иначе рисуется своя. За неё окно перетаскивается, за края меняется размер. У каждого стиля свой вид кнопок. `settings/window.lua`, созданный прежней версией с `decorations = "none"`, переводится на `"auto"` сам при первом запуске; прежний файл остаётся в `backups/before-auto-frame/`.

Значки и оформление настраиваются в `ui.title`: см. [интерфейс](../interface/ui.md#кнопки-окна).

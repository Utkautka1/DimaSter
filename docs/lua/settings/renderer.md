# Рендерер, настройки вывода и пользовательские Lua-рендереры

DimaSter позволяет полностью управлять тем, как и чем рисуется окно терминала — от выбора системного бэкенда (CPU по умолчанию или опциональный GPU) до тонкой настройки пикселей, сглаживания, фильтрации картинок, повреждённых полос и полной замены алгоритма отрисовки собственным модулем на Lua.

**Новичку — с чего начать:**
- По умолчанию работает встроенный **CPU-рендерер** без сторонних графических библиотек — ничего дополнительно настраивать не нужно.
- Чтобы изменить параметры вывода, создайте или отредактируйте файлы в `~/.config/dimaster/settings/` (или переопределите их в `local.lua`).
- Если вы написали свой Lua-рендерер и экран выглядит не так, как ожидалось, нажмите **`Super+Shift+P`** и выберите **«Стандартный CPU-рендерер — сбросить Lua-настройки»** — это мгновенно вернёт встроенную отрисовку без перезапуска.

---

## Содержание

1. [Режимы рендера: CPU и GPU](#режимы-рендера-cpu-и-gpu)
2. [Быстрое переключение и сброс через Super+Shift+P](#быстрое-переключение-и-сброс-через-supershiftp)
3. [Файлы Lua-настроек рендера](#файлы-lua-настроек-рендера)
   - [settings/renderer.lua](#settingsrendererlua)
   - [settings/render_pixels.lua](#settingsrender_pixelslua)
   - [settings/render_glyphs.lua](#settingsrender_glyphslua)
   - [settings/render_images.lua](#settingsrender_imageslua)
   - [settings/render_damage.lua](#settingsrender_damagelua)
4. [API пользовательского Lua-рендерера (renderers/*.lua)](#api-пользовательского-lua-рендерера-rendererslua)
   - [Жизненный цикл и контракт модуля](#жизненный-цикл-и-контракт-модуля)
   - [Входные параметры функции render](#входные-параметры-функции-render)
   - [Методы буфера кадра fb](#методы-буфера-кадра-fb)
   - [Отличие быстрого встроенного пути от Lua-рендерера](#отличие-быстрого-встроенного-пути-от-lua-рендерера)
   - [Ошибки и автоматический fallback](#ошибки-и-автоматический-fallback)
5. [Готовые рецепты и конфигурации](#готовые-рецепты-и-конфигурации)
6. [Диагностика проблем](#диагностика-проблем)

---

## Режимы рендера: CPU и GPU

### Стандартный CPU-рендерер (по умолчанию)

Встроенный CPU-рендерер работает на любом Linux-десктопе и не загружает в процесс драйверы Vulkan/OpenGL и `libLLVM`:
- **Растеризация** прямоугольников, глифов, цветных emoji, подчёркиваний, курсора и картинок выполняется собственным кодом DimaSter.
- **Отслеживание повреждённых областей (`damage`)** перерисовывает только изменившиеся строки кадра и переносит строки при прокрутке сдвигом памяти.
- **Вывод в Wayland**: напрямую через `wl_shm` с анонимной общей памятью (`libc::memfd_create`, двойная буферизация с `wl_buffer.release` и `ARGB8888` с поддержкой прозрачности окна) и системный `libwayland-client`; окно и ввод работают через нативный `xdg-shell` + `libxkbcommon`.
- **Вывод в X11**: напрямую через системную библиотеку `libX11` (`XGetWindowAttributes`, `XCreateGC`, `XCreateImage`, `XPutImage`) с поддержкой 32-битного ARGB-визуала и XIM/XKB (принудительный выбор X11: `DIMASTER_BACKEND=x11` или `WINIT_UNIX_BACKEND=x11`).
- **Зависимости**: ни `dimaster-render`, ни оконная подсистема `dimaster` не используют `wgpu`, `naga`, `softbuffer`, `winit`, `accesskit_winit`, `sctk-adwaita`, `tiny-skia`, `svgtypes`, `wayland-client`, `wayland-backend`, `memmap2` или `rustix`.

### Опциональный GPU-рендерер (`--features gpu`)

GPU-бэкенд изолирован за флагом компиляции `--features gpu`. В обычной CPU-сборке код `wgpu` и `naga` полностью исключён на этапе компиляции.

Чтобы собрать DimaSter с поддержкой видеокарты:

```bash
cargo build --release --features gpu
```

В GPU-режиме:
- используется `wgpu` (сначала пробует Vulkan, при недоступности откатывается на OpenGL);
- становятся доступны пользовательские WGSL-шейдеры (`window.shader`, `window.shader_bg`, `window.shader_animate` — см. [Окно](window.md)).

---

## Быстрое переключение и сброс через Super+Shift+P

Откройте палитру команд нажатием **`Super+Shift+P`** (или `Ctrl+Shift+P`, если не переназначено в [settings/keys.lua](keys.md)):

| Пункт в палитре | Действие (`Action`) | Когда виден | Что делает немедленно |
|---|---|---|---|
| **«Стандартный CPU-рендерер — сбросить Lua-настройки»** | `reset_default_cpu_renderer` | Всегда | Сбрасывает `config.renderer` к значениям по умолчанию, отключает `custom_renderer`, если был активен GPU — переключает бэкенд на CPU и сразу перерисовывает окно. |
| **«Переключиться на GPU-рендерер»** | `select_gpu_renderer` | Только в сборках с `--features gpu` | Переключает активный бэкенд текущего окна на GPU без перезапуска (если видеокарта и драйвер доступны). |

> **Важно:** сброс через палитру действует немедленно в текущей сессии и не перезаписывает ваши файлы в `~/.config/dimaster/` на диске — чтобы закрепить выбор постоянно, обновите `settings/renderer.lua` или `local.lua`.

---

## Файлы Lua-настроек рендера

Все перечисленные ниже файлы подключаются автоматически в порядке слоёв (`lib/layers.lua`). Вы можете редактировать каждый файл отдельно или переопределять нужные ключи в `local.lua`. Любой параметр можно менять без перезапуска (горячая перезагрузка, кроме `render_glyphs.atlas_size`, который фиксируется при первом создании атласа).

### `settings/renderer.lua`

Отвечает за выбор активного рендерера, подключение пользовательского Lua-модуля и общие параметры цикла кадров.

| Ключ | Тип | По умолчанию | Допустимые значения | Описание и взаимодействие |
|---|---|---|---|---|
| `renderer.active` | `string` | `"cpu"` | `"cpu"`, `"gpu"`, `"lua:<имя>"` | Активный бэкенд. `"gpu"` требует сборки с `--features gpu` (в CPU-сборке безопасно используется CPU). Формат `"lua:minimal"` эквивалентен `custom_renderer = "minimal"`. |
| `renderer.custom_renderer` | `string \| nil` | `nil` | имя файла без `.lua` или `nil` | Имя модуля в `~/.config/dimaster/renderers/<имя>.lua`. При изменении подхватывается при горячей перезагрузке. |
| `renderer.fps_limit` | `integer` | `0` | `0` или `> 0` | Ограничение частоты кадров в секунду (`0` — без ограничения). |
| `renderer.smooth_scroll` | `boolean` | `true` | `true`, `false` | Плавная прокрутка содержимого терминала. |

Поддерживается также краткий формат (обратная совместимость):

```lua
-- Краткая запись в local.lua или init.lua:
return { renderer = "cpu" }
```

Полный табличный формат:

```lua
-- settings/renderer.lua
return {
  renderer = {
    active = "cpu",
    custom_renderer = nil,
    fps_limit = 0,
    smooth_scroll = true,
  },
}
```

---

### `settings/render_pixels.lua`

Управляет цветовым форматом, альфа-смешиванием и прозрачностью фона.

| Ключ | Тип | По умолчанию | Допустимые значения | Описание и взаимодействие |
|---|---|---|---|---|
| `render_pixels.alpha_mode` | `string` | `"premultiplied"` | `"premultiplied"`, `"straight"` | Режим композитинга альфа-канала. |
| `render_pixels.color_format` | `string` | `"argb8888"` | `"argb8888"`, `"xrgb8888"` | Формат пикселей буфера кадра. На Wayland и X11 ARGB8888 сохраняет прозрачность окна. |
| `render_pixels.premultiplied_alpha` | `boolean` | `true` | `true`, `false` | Умножать ли RGB-каналы фона на альфу (композиторы Wayland и 32-bit X11 ожидают `true`). |
| `render_pixels.opacity` | `number` | `1.0` | `0.0 ..= 1.0` | Множитель непрозрачности рендера; перемножается с `window.opacity` из [settings/window.lua](window.md). Значения вне диапазона `0.0..=1.0` вызывают ошибку конфига. |

```lua
-- settings/render_pixels.lua
return {
  render_pixels = {
    alpha_mode = "premultiplied",
    color_format = "argb8888",
    premultiplied_alpha = true,
    opacity = 1.0,
  },
}
```

---

### `settings/render_glyphs.lua`

Управляет растеризацией шрифтовых глифов, лигатурами, цветными глифами (emoji) и размером атласа.

| Ключ | Тип | По умолчанию | Допустимые значения | Описание и взаимодействие |
|---|---|---|---|---|
| `render_glyphs.antialiasing` | `boolean` | `true` | `true`, `false` | Сглаживание краёв глифов. При `false` используется пороговая бинаризация (чёткий пиксельный край без полутонов). |
| `render_glyphs.ligatures` | `boolean` | `true` | `true`, `false` | Включение OpenType-лигатур (например `->`, `!=`). Итоговое значение объединяется через логическое «И» с корневым ключом `ligatures` в `font.lua`. |
| `render_glyphs.color_glyphs` | `boolean` | `true` | `true`, `false` | Рисовать ли цветные глифы (emoji) их собственными цветами (`true`) или монохромно в цвет текста (`false`). |
| `render_glyphs.atlas_size` | `integer` | `2048` | `256 ..= 8192` | Сторона квадратного атласа глифов в пикселях (ограничивается `256..=8192`). В CPU- и GPU-режимах обновляется горячо: при смене размера буфер/текстура атласа и `BindGroup` пересоздаются, а кэш слотов перестраивается. |

```lua
-- settings/render_glyphs.lua
return {
  render_glyphs = {
    antialiasing = true,
    ligatures = true,
    color_glyphs = true,
    atlas_size = 2048,
  },
}
```

---

### `settings/render_images.lua`

Управляет масштабированием и порядком слоёв картинок (обоев и inline-изображений `icat`/Kitty/Sixel).

| Ключ | Тип | По умолчанию | Допустимые значения | Описание и взаимодействие |
|---|---|---|---|---|
| `render_images.filtering` | `string` | `"linear"` | `"linear"`, `"nearest"` | Режим фильтрации при масштабировании: билинейная интерполяция (`"linear"`) или ближайший сосед (`"nearest"`, идеально для пиксель-арта и резких скриншотов). |
| `render_images.layer_order` | `string` | `"under_text"` | `"under_text"`, `"over_text"` | Порядок слоёв: `"under_text"` — обои и картинки под текстом (стандартно); `"over_text"` — картинки рисуются поверх текстовых ячеек (оверлей остаётся самым верхним слоем). |

```lua
-- settings/render_images.lua
return {
  render_images = {
    filtering = "linear",
    layer_order = "under_text",
  },
}
```

---

### `settings/render_damage.lua`

Управляет инкрементальной перерисовкой кадра и оптимизациями прокрутки CPU-бэкенда.

| Ключ | Тип | По умолчанию | Допустимые значения | Описание и взаимодействие |
|---|---|---|---|---|
| `render_damage.enabled` | `boolean` | `true` | `true`, `false` | Включает отслеживание изменившихся горизонтальных полос кадра. При `false` каждый кадр перерисовывается целиком (полезно для отладки или глобальных эффектов). |
| `render_damage.scroll_copy` | `boolean` | `true` | `true`, `false` | При прокрутке копирует неизменившиеся строки внутри буфера (`copy_within`) вместо повторной растеризации глифов. |
| `render_damage.frame_cache` | `boolean` | `true` | `true`, `false` | Кэширование истории полос предыдущих кадров для double-buffering (Wayland `age`). |

```lua
-- settings/render_damage.lua
return {
  render_damage = {
    enabled = true,
    scroll_copy = true,
    frame_cache = true,
  },
}
```

---

## API пользовательского Lua-рендерера (`renderers/*.lua`)

Пользователь может полностью заменить алгоритм отрисовки CPU-бэкенда, создав файл `~/.config/dimaster/renderers/<имя>.lua` и указав его в `settings/renderer.lua`:

```lua
-- settings/renderer.lua
return {
  renderer = {
    active = "lua:minimal",
    custom_renderer = "minimal",
  },
}
```

### Жизненный цикл и контракт модуля

1. **Загрузка**: файл `renderers/<имя>.lua` выполняется один раз при старте или при горячей перезагрузке конфига (`reload`). Он должен вернуть Lua-таблицу с функцией `render(fb, background, quads)`.
2. **Отрисовка кадра**: на каждом кадре CPU-бэкенд передаёт в `M.render` безопасный буфер `fb`, цвет фона `background` и список примитивов сцены `quads`.
3. **Сброс**: при переключении `custom_renderer = nil` или вызове `Super+Shift+P` → «Стандартный CPU-рендерер — сбросить Lua-настройки» модуль немедленно отключается.

### Входные параметры функции `render`

```lua
function M.render(fb, background, quads)
```

- **`fb`** (`FrameBuffer` userdata): безопасный интерфейс к пиксельному буферу кадра, атласу глифов и картинкам сцены. Прямой доступ к памяти за пределами буфера исключён — все координаты автоматически обрезаются (clipping).
- **`background`** (`integer`, `0xAARRGGBB`): уже подготовленный цвет фона текущей темы с учётом `opacity` и `premultiplied_alpha`.
- **`quads`** (`table`, 1-based массив): список всех примитивов кадра (`1 .. #quads`), собранных для текущего состояния терминала (фоны ячеек, глифы, курсор, выделение, подчёркивания). Каждый элемент — таблица с полями:
  - `x`, `y` (`number`) — позиция левого верхнего угла в пикселях;
  - `w`, `h` (`number`) — ширина и высота прямоугольника в пикселях;
  - `color` (`integer`) — цвет и битовые флаги примитива (`0xAARRGGBB`);
  - `solid` (`boolean`) — `true`, если это сплошная заливка/линия/курсор; `false`, если это глиф из атласа.

### Методы буфера кадра `fb`

| Метод | Аргументы | Возвращает | Описание |
|---|---|---|---|
| `fb:width()` | — | `integer` | Ширина буфера кадра в пикселях. |
| `fb:height()` | — | `integer` | Высота буфера кадра в пикселях. |
| `fb:clear(color)` | `color: integer` | — | Заливает весь буфер 32-битным цветом `0xAARRGGBB`. |
| `fb:set_pixel(x, y, color)` | `x, y, color: integer` | — | Безопасно устанавливает один пиксель с проверкой границ и текущего `clip`. |
| `fb:fill_rect(x, y, w, h, color)` | `x, y, w, h, color: integer` | — | Быстрая заливка непрозрачного прямоугольника цветом `0xAARRGGBB`. |
| `fb:blend_rect(x, y, w, h, color, alpha)` | `x, y, w, h, color: integer, alpha: number` | — | Рисует полупрозрачный прямоугольник с альфа-смешиванием (`alpha` в `0.0..=1.0`). |
| `fb:draw_quad(index0)` | `index0: integer` | `boolean` | Рисует примитив сцены с **0-based** индексом (`i - 1` для элемента `quads[i]`) через быстрый встроенный растеризатор (включая глифы из атласа). |
| `fb:draw_quad_at(index0, x, y, color)` | `index0: integer, x, y: number, color: integer \| nil` | `boolean` | Рисует примитив сцены со сдвигом на `(x, y)` и опциональной заменой RGB-цвета (`nil` — оставить исходный цвет). |
| `fb:draw_all_quads()` | — | — | Рисует все примитивы сцены (`quads`) на нативной скорости Rust-цикла. |
| `fb:draw_images(only_wallpaper)` | `only_wallpaper: boolean?` | — | Отрисовывает картинки сцены: если `true` — только обои; если `false` или опущено — остальные картинки (`icat`). |
| `fb:draw_overlay()` | — | — | Отрисовывает интерфейс поверх терминала (скроллбар, палитру команд, подсказки). |
| `fb:atlas_size()` | — | `integer, integer` | Возвращает ширину и высоту атласа глифов `(w, h)`. |
| `fb:atlas_pixel(x, y)` | `x, y: integer` | `{r, g, b, a} \| nil` | Читает RGBA-значения текселя из атласа глифов (или `nil` за пределами). |
| `fb:image_count()` | — | `integer` | Возвращает количество картинок в текущей сцене. |

### Отличие быстрого встроенного пути от Lua-рендерера

- **Встроенный CPU-рендерер** работает целиком в скомпилированном Rust-коде с инкрементальным `damage` и сдвигом строк без аллокаций и FFI-переходов на кадр.
- **Пользовательский Lua-рендерер** создаёт таблицу `quads` и вызывает Lua VM на каждый кадр. Если вы вызываете `fb:set_pixel` в двойном цикле Lua по всем пикселям 1920×1080 (~2 млн вызовов), это будет ощутимо медленнее встроенного пути.
- **Рекомендация для высокой скорости**: используйте массовые методы `fb:clear`, `fb:draw_images`, `fb:draw_all_quads`, `fb:fill_rect`, `fb:blend_rect` и `fb:draw_overlay` — внутри они выполняются в нативном Rust-коде.

### Ошибки и автоматический fallback

Вы не можете «сломать» окно терминала ошибкой в Lua-рендерере:
1. Если `renderers/<имя>.lua` не найден или содержит синтаксическую ошибку при загрузке — в лог пишется ошибка, а окно остаётся на стандартном CPU-рендерере.
2. Если ошибка возникла **во время** выполнения `M.render(...)`:
   - DimaSter логирует сообщение об ошибке в `log::error`;
   - автоматически отключает сбойный пользовательский рендерер (`custom = None`);
   - сбрасывает историю `Damage` (`Damage::default()`);
   - немедленно перерисовывает **весь кадр** стандартным CPU-рендерером, чтобы на экране не осталось пустых или повреждённых участков.

---

## Готовые рецепты и конфигурации

### Рецепт 1: Минимальный рабочий Lua-рендерер (`renderers/minimal.lua`)

Полностью воспроизводит порядок слоёв стандартного терминала и добавляет верхнюю акцентную полосу:

```lua
-- ~/.config/dimaster/renderers/minimal.lua
local M = {}

function M.render(fb, background, quads)
  fb:clear(background)
  fb:draw_images(true)     -- обои под текстом
  fb:draw_all_quads()      -- фон ячеек, глифы, курсор, выделение
  fb:fill_rect(0, 0, fb:width(), 3, 0xff89b4fa)
  fb:draw_images(false)    -- inline-картинки
  fb:draw_overlay()        -- скроллбар, палитра команд, подсказки
end

return M
```

Подключение в `settings/renderer.lua`:

```lua
return {
  renderer = {
    active = "lua:minimal",
    custom_renderer = "minimal",
  },
}
```

### Рецепт 2: CRT-сканлайны и мягкая виньетка (`renderers/crt.lua`)

Рисует текст с лёгкой тенью для выбранных глифов и добавляет полупрозрачные горизонтальные сканлайны:

```lua
-- ~/.config/dimaster/renderers/crt.lua
local M = {}

function M.render(fb, background, quads)
  fb:clear(background)
  fb:draw_images(true)

  -- Рисуем фон и сдвинутую тень только для глифов, затем сам примитив
  for i = 1, #quads do
    local q = quads[i]
    if not q.solid then
      fb:draw_quad_at(i - 1, q.x + 1, q.y + 1, 0x000000)
    end
    fb:draw_quad(i - 1)
  end

  -- Сканлайны через каждые 4 пикселя по вертикали
  local w, h = fb:width(), fb:height()
  for y = 0, h - 1, 4 do
    fb:blend_rect(0, y, w, 1, 0x000000, 0.18)
  end

  fb:draw_images(false)
  fb:draw_overlay()
end

return M
```

### Рецепт 3: Пиксель-арт и чёткие шрифты без сглаживания

```lua
-- local.lua
return {
  render_glyphs = {
    antialiasing = false,
    ligatures = false,
    color_glyphs = true,
  },
  render_images = {
    filtering = "nearest",
    layer_order = "under_text",
  },
}
```

### Рецепт 4: Максимальная отзывчивость и экономия ресурсов (CPU)

```lua
-- local.lua
return {
  renderer = {
    active = "cpu",
    custom_renderer = nil,
    fps_limit = 0,
    smooth_scroll = false,
  },
  render_damage = {
    enabled = true,
    scroll_copy = true,
    frame_cache = true,
  },
}
```

---

## Диагностика проблем

| Проблема | Вероятная причина | Как исправить |
|---|---|---|
| В логе `Ошибка конфига ... error converting Lua string to table` | Старая сборка ожидала таблицу там, где задана строка `renderer = "cpu"`, или наоборот. | Обновитесь до актуальной версии — поддерживаются оба формата (`renderer = "cpu"` и `renderer = { active = "cpu" }`). |
| Включил `renderer.active = "gpu"`, но используется CPU | Бинарник собран без `--features gpu`, либо в системе нет рабочего драйвера Vulkan/OpenGL. | Пересоберите с `cargo build --release --features gpu` и проверьте наличие `vulkan-icd-loader` / Mesa. |
| В палитре `Super+Shift+P` нет пункта «Переключиться на GPU-рендерер» | Это сборка только с CPU-бэкендом (без `--features gpu`). | Используйте CPU-рендерер или соберите с `--features gpu`. |
| После подключения `renderers/*.lua` терминал переключился обратно на обычный рендер | В Lua-скрипте произошла ошибка во время `M.render` или не найдена функция `render`. | Проверьте лог запуска терминала (`RUST_LOG=info dimaster`); принудительно сбросить можно через `Super+Shift+P` → «Стандартный CPU-рендерер — сбросить Lua-настройки». |
| Свой рендерер тормозит при большом окне | В `M.render` выполняется попиксельный цикл на Lua (`fb:set_pixel` для каждого пикселя). | Замените вложенные циклы на пакетные вызовы `fb:clear`, `fb:fill_rect`, `fb:blend_rect`, `fb:draw_all_quads`. |
| При изменении `render_glyphs.atlas_size` размер атласа не меняется | Атлас создаётся один раз при старте приложения и не пересоздаётся на лету. | Перезапустите терминал после изменения `atlas_size`. |
| Прозрачность окна не работает на X11 | Композитор X11 отключён (например, не запущен `picom`), либо `render_pixels.premultiplied_alpha = false`. | Запустите композитор X11 и убедитесь, что `premultiplied_alpha = true` и `window.opacity < 1.0`. |

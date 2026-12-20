# Слои и контекст `dimaster`

[← к оглавлению](../README.md)

Конфигурация DimaSter строится как каскад независимых Lua-файлов. Каждый следующий слой уточняет или перекрывает предыдущий, а глобальная таблица `dimaster` позволяет делать динамические ветвления под хост, композитор, сессию и SSH.

---

## Содержание

1. [Порядок загрузки слоёв](#порядок-загрузки-слоёв)
2. [Правила слияния (merge)](#правила-слияния-merge)
3. [Глобальный контекст `dimaster`](#глобальный-контекст-dimaster)
4. [Модули и `require`](#модули-и-require)
5. [Примеры каскадного объединения и диагностики](#примеры-каскадного-объединения-и-диагностики)

---

## Порядок загрузки слоёв

Перечень слоёв задаётся в `lib/layers.lua` и выполняется сверху вниз:

1. `settings/appearance.lua`, `settings/font.lua`, `settings/window.lua`, `settings/effects.lua`, `settings/behavior.lua`, `settings/keys.lua`
2. `settings/renderer.lua`, `settings/render_pixels.lua`, `settings/render_glyphs.lua`, `settings/render_images.lua`, `settings/render_damage.lua`
3. `settings/ui.lua` (с фоллбэком на `ui.lua` в корне конфига)
4. `profiles/desktop/<окружение>.lua` — например `hyprland`, `gnome`, `kde`, `sway`
5. `profiles/session/<сессия>.lua` — `wayland` или `x11`
6. `profiles/ssh.lua` — загружается только внутри SSH-сессии (`dimaster.ssh == true`)
7. `profiles/<имя>.lua` — при запуске с переменной `DIMASTER_PROFILE=<имя>`
8. `hosts/<имя машины>.lua` — настройки конкретной машины
9. `local.lua` — ваши личные правки (самый сильный файловый слой)
10. Программные переопределения плагинов через `dimaster.set(...)` (поверх файлов до перезагрузки)

> **Важно:** отсутствующий файл просто пропускается. Если файл существует, он обязан вернуть Lua-таблицу (`return { ... }`). Весь конфиг при желании можно держать и в одном файле `init.lua`.

---

## Правила слияния (`lib/merge.lua`)

Разные типы полей объединяются по-разному, чтобы в `local.lua` не приходилось копировать целые секции:

| Тип поля | Поведение при слиянии | Примеры |
|---|---|---|
| Именованная таблица (словарь) | Глубокое слияние по ключам: старые ключи сохраняются, новые добавляются или перезаписываются | `font`, `window`, `renderer`, `render_pixels`, `colors`, `smart`, `tuning`, `limits` |
| Список (массив) | Заменяется **целиком** списком из более позднего слоя | `shell`, `ansi`, `tiling`, `ui.title.buttons`, `help.skip`, `tuning.picker_skip` |
| Привязки клавиш `keys` | **Складываются** из всех слоёв; чтобы очистить встроенные бинды, укажите `clear_default_keys = true` | `keys` в `settings/keys.lua`, `settings/binds.lua`, `local.lua` |
| Скаляр (`string`, `number`, `boolean`) | Последнее значение побеждает | `theme`, `language`, `scrollback`, `renderer` (строковый вид) |

---

## Глобальный контекст `dimaster`

Таблица `dimaster` доступна в любом файле настроек, в `plugins/*.lua` и в `tools/fetch.lua`:

| Поле | Тип | Содержимое |
|---|---|---|
| `dimaster.hostname` | `string` | Санитизированное имя текущей машины |
| `dimaster.desktop` | `string` | Текущее окружение рабочего стола в нижнем регистре (`hyprland`, `gnome`, `sway`, `kde`, …) или `""` |
| `dimaster.session` | `string` | Тип дисплейной сессии: `"wayland"`, `"x11"` или `""` |
| `dimaster.ssh` | `boolean` | `true`, если процесс запущен внутри SSH-сессии |
| `dimaster.profile` | `string` | Значение `DIMASTER_PROFILE` (или `""`) |
| `dimaster.config_dir` | `string` | Абсолютный путь к каталогу конфигурации (`~/.config/dimaster`) |

Так как конфигурация — это полноценный Lua 5.4, значения могут вычисляться динамически при каждой загрузке и горячей перезагрузке:

```lua
local night = tonumber(os.date("%H")) >= 20
return { theme = night and "catppuccin-mocha" or "gruvbox-dark" }
```

*(Условие вычисляется в момент загрузки/перезагрузки конфига, а не по фоновому таймеру.)*

---

## Модули и `require`

`require` ограничен каталогом настроек (`package.path` указывает на `~/.config/dimaster`):
- встроенные модули: `require("lib.merge")`, `require("lib.layers")`;
- ваши собственные переиспользуемые таблицы: положите `colors.lua` в `~/.config/dimaster/` и подключите `local colors = require("colors")`.

```lua
-- settings/font.lua
return { font = { family = "Fira Code", size = 11 } }
```

```lua
-- local.lua (переопределяет только кегль, сохраняя family = "Fira Code")
return { font = { size = 14 } }
```

```lua
-- colors.lua в каталоге настроек
return { accent = "#cba6f7" }
```

```lua
-- local.lua
local colors = require("colors")
return { smart = { glow_color = colors.accent } }
```

---

## Примеры каскадного объединения и диагностики

- **Отладка слоёв без редактирования файлов**: выполните `dimaster ctl lua 'return dimaster'` в запущенном окне, чтобы увидеть точные значения контекста (`desktop`, `session`, `hostname`, `config_dir`).
- **Ошибка в одном из слоёв**: если хотя бы один файл содержит синтаксическую ошибку или не возвращает таблицу, загрузка прерывается, терминал оставляет прошлую рабочую конфигурацию и выводит точное имя проблемного файла и строку в `stderr`.
- **Порядок `renderer`**: если в одном слое написано `renderer = "cpu"`, а в следующем `renderer = { active = "lua:minimal", fps_limit = 60 }`, побеждает табличное определение.

# С чего начать

[← к оглавлению](README.md)

DimaSter полностью настраивается через файлы Lua 5.4 в каталоге `~/.config/dimaster` (или `$XDG_CONFIG_HOME/dimaster`). Любые изменения применяются на лету — сразу после сохранения файла.

---

## Первые пять минут

1. Откройте `~/.config/dimaster/local.lua`. Это ваш личный слой: мастер настройки его никогда не перезаписывает, и он перекрывает все остальные файлы (`settings/*`, `profiles/*`, `hosts/*`).
2. Напишите в нём таблицу настроек и сохраните файл — терминал автоматически перечитает конфиг и обновит внешний вид, шрифты, привязки и параметры рендера.
3. Если вы экспериментируете с пользовательским рендерером (`renderers/*.lua`) и хотите мгновенно вернуть стандартную отрисовку без правки файлов, нажмите **`Super+Shift+P`** и выберите **«Стандартный CPU-рендерер — сбросить Lua-настройки»**.
4. Если в заголовке окна появилось сообщение об ошибке конфига, продолжают действовать прежние рабочие настройки. Подробный текст ошибки выводится в `stderr` — запустите `RUST_LOG=info dimaster` из другого терминала, чтобы увидеть точную строку и файл.

```lua
return {
  language = "ru",
  theme = "catppuccin-mocha",
  font = { family = "JetBrainsMono Nerd Font", size = 12 },
  renderer = {
    active = "cpu",        -- по умолчанию "cpu"; "gpu" доступен в сборке с --features gpu
    fps_limit = 0,         -- 0 = без ограничения частоты кадров
    smooth_scroll = true,
  },
  window = { opacity = 0.85, blur = true },
  cursor = { shape = "bar", pulse = true },
}
```

---

## Что происходит при первом запуске

1. Мастер настройки ищет существующие конфиги Ghostty, kitty и Alacritty. Если находит — предлагает перенести цвета и параметры; если переносить нечего, пропускает этот шаг.
2. Разворачивает стартовую структуру файлов в `~/.config/dimaster` (`init.lua`, `local.lua`, `lib/`, `settings/*`). Для полного набора шаблонов используйте `dimaster --setup --full`.
3. Показывает краткое приветствие с горячими клавишами ([`help.welcome`](settings/help.md)) и запускает ваш shell.

| Клавиша | Что делает |
|---|---|
| `→` | принять подсказку команды |
| `Tab` | [меню дополнения](settings/native.md): команды, флаги, файлы |
| `↑` / `↓` | команды из истории с тем же началом |
| `Ctrl+Shift+H` | история команд |
| `Ctrl+Shift+G` | частые папки |
| `Super+Shift+P` / `Ctrl+Shift+P` | полная палитра команд (включая сброс и переключение рендерера) |

Если команда упала из-за прав, опечатки или отсутствующей программы, появится [совет](settings/help.md).

---

## Сколько Lua нужно знать

| Конструкция | Пример | Что значит |
|---|---|---|
| таблица | `{ size = 12, ligatures = true }` | набор «ключ = значение» |
| список | `{ "/usr/bin/fish", "-l" }` | значения по порядку |
| строка | `"#1e1e2e"`, `"ctrl+shift"` | текст в кавычках |
| комментарий | `-- заметка` | игнорируется при выполнении |
| условие | `dimaster.ssh and 10 or 12` | «если … то … иначе» |

Между элементами таблицы нужна запятая. Лишняя запятая после последнего элемента не считается ошибкой.

---

## Что в каком файле менять

Вы можете менять всё прямо в `local.lua` или раскладывать настройки по профильным файлам внутри `~/.config/dimaster`:

| Хочу изменить | Где | Подробная справка |
|---|---|---|
| личные правки поверх всех слоёв | `local.lua` | [Слои и контекст](core/layers.md) |
| шрифт, кегль, лигатуры, отступы, тему, курсор | `settings/appearance.lua`, `settings/font.lua` | [Внешний вид](settings/appearance.md), [Шрифт](settings/font.md) |
| окно, прозрачность, декорации, WGSL-шейдеры (`gpu`) | `settings/window.lua` | [Окно](settings/window.md) |
| выбор рендерера (`cpu`/`gpu`/`lua:<имя>`), FPS, скролл | `settings/renderer.lua` | [Рендерер](settings/renderer.md) |
| формат пикселей, альфа-смешивание, `opacity` | `settings/render_pixels.lua` | [Рендерер](settings/renderer.md#settingsrender_pixelslua) |
| сглаживание глифов, цветные emoji, размер атласа | `settings/render_glyphs.lua` | [Рендерер](settings/renderer.md#settingsrender_glyphslua) |
| фильтрация картинок (`linear`/`nearest`) и порядок слоёв | `settings/render_images.lua` | [Рендерер](settings/renderer.md#settingsrender_imageslua) |
| повреждённые полосы, перенос строк, кэш кадров | `settings/render_damage.lua` | [Рендерер](settings/renderer.md#settingsrender_damagelua) |
| собственный алгоритм отрисовки кадра на Lua | `renderers/<имя>.lua` | [API Lua-рендерера](settings/renderer.md#api-пользовательского-lua-рендерера-rendererslua) |
| заголовок, палитру, панели, плашку копирования | `settings/ui.lua` (или `ui.lua`) | [Вид интерфейса](interface/ui.md) |
| строку статуса | `ui/statusbar.lua` (или `statusbar.lua`) | [Строка статуса](interface/statusbar.md) |
| фигуры и графики поверх окна | `ui/draw.lua` (или `draw.lua`) | [Свободное рисование](interface/draw.md) |
| вывод `dimaster fetch` | `tools/fetch.lua` (или `fetch.lua`) | [fetch](fetch/fetch.md) |
| меню `Tab`, стрелки, сокращения, алиасы | `local.lua`, таблица `native` | [native](settings/native.md) |
| советы и приветствие | `local.lua`, таблица `help` | [help](settings/help.md) |
| тайминги и клавиши подсказок | `local.lua`, таблица `tuning` | [tuning](settings/tuning.md) |
| защитные пределы и мелкие размеры | `local.lua`, таблица `limits` | [limits](settings/limits.md) |
| свои команды и реакции на события | `plugins/*.lua` | [Плагины](plugins/plugins.md) |

---

## Быстрая диагностика при старте

- **«Ошибка конфига ...» в логе или заголовке**: проверьте запятые в таблицах и типы полей (например, `render_pixels.opacity` строго в `0.0..=1.0`).
- **Нет прозрачности на X11**: убедитесь, что запущен X11-композитор (например `picom` или `kwin`), `render_pixels.color_format = "argb8888"` и `window.opacity < 1.0`.
- **Выбрали `renderer.active = "gpu"`, но работает CPU**: бинарник собран без `--features gpu` либо недоступен драйвер Vulkan/OpenGL.
- **Свой `renderers/<имя>.lua` не применяется или сбросился**: проверьте лог (`RUST_LOG=info dimaster`); при любой runtime-ошибке в скрипте DimaSter автоматически очищает damage и возвращает встроенный CPU-рендерер, чтобы окно не оставалось пустым.

# Команды и управление из консоли (`CLI` и `dimaster ctl`)

[← к оглавлению](README.md)

DimaSter объединяет в одном бинарнике терминал, набор встроенных консольных утилит, режим headless-тестирования и сокет удалённого управления открытыми окнами.

---

## Содержание

1. [Режимы запуска `dimaster`](#режимы-запуска-dimaster)
2. [`dimaster ctl`: удалённое управление окнами](#dimaster-ctl-удалённое-управление-окнами)
3. [Переменные окружения](#переменные-окружения)
4. [Практические сценарии](#практические-сценарии)
5. [Диагностика](#диагностика)

---

## Режимы запуска `dimaster`

| Команда | Назначение |
|---|---|
| `dimaster` | Открывает новое окно с вашим shell (интеграция shell подключается автоматически) |
| `dimaster -e <программа> [арг…]` / `dimaster -- <программа> [арг…]` | Запускает указанную программу напрямую без shell-обвязки |
| `dimaster --class|--app-id <имя> …` | Задаёт собственный `app_id` (Wayland) / `WM_CLASS` (X11); поддерживает `--flag=value` |
| `dimaster --title|-T|--window-title <текст> …` | Задаёт начальный заголовок окна (совместимо с `foot`, `kitty`, `ghostty`) |
| `dimaster --working-directory|-D|--directory|-d <путь> …` | Задаёт стартовый рабочий каталог shell/команды |
| `dimaster --font <имя>` / `--font-size <pt>` | Переопределяет шрифт или размер кегля на один запуск |
| `dimaster --fullscreen|-F` | Открывает окно сразу во весь экран |
| `dimaster --hold` | Не закрывает окно после завершения команды `-e` / `--` |
| `dimaster --version|-V|-v` | Выводит версию `dimaster` |
| `dimaster --setup [--full]` | Запускает мастер настройки; `--full` дополнительно разворачивает шаблоны в `ui/`, `tools/`, `profiles/` |
| `dimaster --headless <команда>` | Выполняет команду без создания GUI-окна и выводит итоговый экран терминала в stdout |
| `dimaster top`, `dimaster mon` | Открывает встроенный [монитор системы и процессов](settings/monitor.md) |
| `dimaster view [флаги] <файл…>` | Просмотрщик CSV/TSV/JSON/Parquet/XLSX таблиц ([справка](view.md)) |
| `dimaster docker` | Интерактивный интерфейс контейнеров ([справка](docker.md)) |
| `dimaster fetch [--logo <файл>]` | Системная сводка ([справка](fetch/fetch.md)) |
| `dimaster icat <файл…>` | Отображение изображений и видео внутри окна DimaSter (Kitty/Sixel) |
| `dimaster ssh-terminfo <хост>` | Устанавливает terminfo `xterm-dimaster` на удалённый сервер по SSH |
| `dimaster help` | Выводит краткую справку по подкомандам |

---

## `dimaster ctl`: удалённое управление окнами

Работает при `remote_control = true` (включено по умолчанию). Изнутри окна DimaSter команда автоматически находит текущее окно через переменную окружения; из внешнего терминала при нескольких открытых окнах укажите `DIMASTER_SOCKET`.

| Подкоманда | Что делает |
|---|---|
| `dimaster ctl list` | Показывает список всех открытых окон и пути их Unix-сокетов |
| `dimaster ctl info` | Выводит PID, заголовок, рабочий каталог и размер сетки окна |
| `dimaster ctl get-text` | Возвращает видимый текст экрана терминала |
| `dimaster ctl send-text '<текст>'` | Вводит текст в активную программу терминала |
| `dimaster ctl action <имя>` | Выполняет любое действие из [списка действий](settings/keys.md) (например `command_palette`, `reset_default_cpu_renderer`) |
| `dimaster ctl set-title '<строка>'` | Меняет заголовок окна |
| `dimaster ctl notify '<текст>'` | Показывает всплывающее уведомление (или `notify '<заголовок>' '<текст>'`) |
| `dimaster ctl set-skin <имя>` | Переключает скин витрины (`default` сбрасывает) |
| `dimaster ctl set-style <имя>` | Переключает стиль оформления (`default` сбрасывает) |
| `dimaster ctl run-plugin <имя> [событие]` | Вызывает команду плагина или событие `dimaster.on` |
| `dimaster ctl lua '<код>'` | Выполняет Lua-выражение в среде плагинов окна и возвращает результат |
| `dimaster ctl reload` | Принудительно перечитывает конфигурацию и плагины |
| `dimaster ctl new-window` | Открывает новое окно DimaSter в текущем рабочем каталоге |

```bash
dimaster ctl action toggle_monitor
dimaster ctl action reset_default_cpu_renderer
dimaster ctl set-style neon
dimaster ctl lua 'return dimaster.size().cols .. "x" .. dimaster.size().rows'
```

---

## Переменные окружения

| Переменная | Назначение |
|---|---|
| `DIMASTER_PROFILE` | Имя профиля из `~/.config/dimaster/profiles/<имя>.lua` |
| `DIMASTER_BACKEND` | Принудительный выбор оконного стека: `x11` (обходит Wayland и запускает нативный `libX11`) |
| `WINIT_UNIX_BACKEND` | Поддерживаемый синоним для принудительного выбора `x11` (`WINIT_UNIX_BACKEND=x11`) |
| `DIMASTER_FONT` | Семейство шрифта, если оно не задано явно в настройках |
| `DIMASTER_TERM` | Значение переменной `TERM` внутри PTY (по умолчанию `xterm-dimaster` / `xterm-256color`) |
| `DIMASTER_SOCKET` | Путь к сокету конкретного окна для `dimaster ctl` |
| `DIMASTER_NO_EXTRAS` | `1` — пропустить установку шрифта и starship в `install.sh` |
| `WGPU_BACKEND` | В GPU-сборках (`--features gpu`) задаёт бэкенд `wgpu` (`vulkan`, `gl`) |
| `RUST_LOG` | Уровень логирования (`warn` по умолчанию; `info` или `debug` для диагностики) |
| `TERM_PROGRAM` | Выставляется самим DimaSter в `"dimaster"` (удобно проверять в `.zshrc`/`.bashrc`) |

---

## Практические сценарии

**Сбросить пользовательский Lua-рендерер из другого терминала при отладке:**

```bash
DIMASTER_SOCKET=$(dimaster ctl list | head -n1 | awk '{print $2}') dimaster ctl action reset_default_cpu_renderer
```

**Автоматически переключать тему по системному скрипту:**

```bash
dimaster ctl set-skin catppuccin-mocha
```

---

## Диагностика

| Ошибка | Причина | Что сделать |
|---|---|---|
| `dimaster ctl` отвечает отказом или не видит окно | Отключён `remote_control = false` или окно было запущено с другим сокетом | Убедитесь, что `remote_control = true`, и проверьте список живых сокетов командой `dimaster ctl list`. |
| Под Wayland хочется протестировать вывод через X11 | По умолчанию при наличии `WAYLAND_DISPLAY` выбирается Wayland | Запустите `DIMASTER_BACKEND=x11 dimaster` (при наличии XWayland или X-сервера). |
| Не видно ошибок загрузки Lua | По умолчанию уровень логов `warn` | Запустите `RUST_LOG=info dimaster` из другого терминала. |

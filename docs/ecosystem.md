# Экосистема `DimaSter` ↔ `DimaSh`

`DimaSter` и `DimaSh` остаются полностью независимыми проектами без общих compile-time зависимостей. Интеграция работает через тонкий runtime-контракт:

## 1. Общая тема (`theme.json`)

- Путь: `$XDG_STATE_HOME/dimas/theme.json` (fallback `~/.local/state/dimas/theme.json`).
- `DimaSter` атомарно экспортирует активную палитру при старте, `dimaster --setup`, смене скина (`Ctrl+Shift+K`) и hot-reload конфига.
- Отключение в Lua:
  ```lua
  return {
    ecosystem = {
      export_theme = false,
    },
  }
  ```
- Поля схемы `version: 1`: `version`, `background`, `foreground`, `accent`, `success`, `warning`, `error`, `muted`, `ansi` (16 hex-цветов).

## 2. Диагностика (`dimaster doctor`)

```sh
dimaster doctor
dimaster doctor --json
```

Проверяет наличие и версии `dimaster`/`dimash`, валидность `theme.json`, наличие `~/.config/dimash/init.lua`, права `0600` у `~/.local/share/dimash/history.jsonl` и контракт `TERM_PROGRAM` / `DIMASTER_SHELL` / `DIMASTER_CAPS`.

## 3. Единый `Edit config`

Пункт **Edit config** (`Ctrl+Shift+P`) показывает `.lua` файлы из `~/.config/dimaster/` и все `.lua` файлы из `~/.config/dimash/` (с префиксом `dimash/`). Перед правкой создаётся резервная копия в `backups/edits/`.

## 4. Исключение дублей и Guard

- Если выбранным shell является `dimash`, `DimaSter` не инжектит `DIMASTER_ALIASES`.
- `dimash guard check --json "<команда>"` выполняет статический AST-анализ без запуска команды (`0` — безопасно, `1` — есть срабатывания).

## 5. Быстрый старт за 3 команды

```sh
dimaster --setup          # создаст конфиги, theme.json и стартовый ~/.config/dimash/init.lua
dimaster doctor           # проверит связку DimaSter + DimaSh
dimash guard check --json "rm -rf /"
```

> Если бинарники установлены в `~/.local/bin` и не находятся в `PATH`, добавьте
> `PATH=$HOME/.local/bin:$PATH` в `~/.config/environment.d/10-local-bin.conf`
> и перезайдите в сессию.

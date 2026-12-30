# Команды проекта и переход по каталогам (`project` и `j`)

[← к оглавлению](../README.md)

Нажатие `Ctrl+Shift+R` (действие `project_commands`) сканирует текущую рабочую директорию и мгновенно предлагает релевантные команды сборки, тестов, запуска и миграций (`Cargo.toml`, `Makefile`, `package.json`, `pyproject.toml`, `justfile`, `Taskfile.yml`, `compose.yaml` и более 20 языков). Клавиша `Enter` запускает выбранную команду (если строка shell пуста), а `Shift+Enter` только вставляет её для редактирования. Дополнительно команда `j` (`native.jump`) позволяет прыгать в частые директории по части имени.

![Команды проекта](../../../assets/screenshots/project-commands.webp)

> **Новичку — с чего начать:**  
> 1. Перейдите в любой проект (`cd ~/code/myapp`) и нажмите `Ctrl+Shift+R`.  
> 2. Чтобы сразу перейти в знакомую директорию из любого места, наберите `j term` или `j docs`.  
> 3. Настраивать приоритет парсеров, свой пакетный менеджер (`pnpm`) и шаблоны команд под свои языки можно через таблицу `project = { ... }`.

---

## Содержание

1. [Безопасность и поведение при SSH (`remote_programs`)](#безопасность-и-поведение-при-ssh-remote_programs)
2. [Встроенные парсеры проектов](#встроенные-парсеры-проектов)
3. [Автоопределение языков по файлам-признакам и `loose`-файлам](#автоопределение-языков-по-файлам-признакам-и-loose-файлам)
4. [Параметры таблицы `project`](#параметры-таблицы-project)
5. [Быстрый переход по папкам (`j`)](#быстрый-переход-по-папкам-j)
6. [Готовые рецепты](#готовые-рецепты)
7. [Диагностика и частые проблемы](#диагностика-и-частые-проблемы)
8. [Связанные документы](#связанные-документы)

---

## Безопасность и поведение при SSH (`remote_programs`)

DimaSter только **читает** файлы конфигурации (ничего не исполняя на фоне, даже в `Makefile`/`justfile`). Так как локальный процесс терминала не имеет прямого доступа к файлам на удалённом сервере, пока на переднем плане запущена удалённая сессия (`ssh`, `mosh-client`, `telnet`, `et`), список команд проекта намеренно скрывается. Изменить список таких программ можно через `project.remote_programs = { "ssh", "kubectl" }` (пустой список `{}` отключает фильтр).

---

## Встроенные парсеры проектов

Каждый формат обрабатывается независимым парсером: синтаксическая ошибка в одном файле не мешает остальным.

| Парсер | Целевые файлы | Что извлекается |
|---|---|---|
| `just` | `justfile` | Рецепты (включая параметры со значениями по умолчанию); скрытые рецепты (`_name`, `[private]`) пропускаются |
| `make` | `Makefile`, `GNUmakefile` | Обычные цели; шаблонные правила (`%.o`), определения переменных и `.PHONY` пропускаются |
| `node` | `package.json`, `composer.json`, `deno.json`, `deno.jsonc` | Сценарии `scripts`; `pre`/`post`-хуки скрыты при наличии основного скрипта. Менеджер выбирается по `packageManager`, затем по lock-файлу (`npm`, `yarn`, `pnpm`, `bun`) |
| `cargo` | `Cargo.toml`, `.cargo/config.toml` | `build`, `test`, `run`, цели `--bin`, `--example`, пакеты workspace `-p`, `clippy`, `fmt` и пользовательские `[alias]` |
| `go` | `go.mod` | `build`, `test`, `vet`, `fmt`, `mod tidy`; `go run .` при `package main` в корне и `go run ./cmd/<name>` для подпакетов |
| `task` | `Taskfile.yml`, `.yaml`, `.dist.yml` | Публичные задачи; задачи с `internal: true` скрыты |
| `python` | `pyproject.toml` | Задачи `poe`, `pdm`, `poetry` и окружений `hatch` |
| `compose` | `compose.yaml`, `docker-compose.yml` | `up`, `down`, `logs`, `build`, `ps` и команды для каждого сервиса |
| `ruby` | `Rakefile`, `bin/rails` | Задачи Rake и команды Rails |
| `dart` | `pubspec.yaml` | Команды `dart` или `flutter` (автоопределение по зависимостям) |
| `matlab` | `*.m` | MATLAB/Octave или Objective-C (по содержимому файла) |
| `markers` | Файлы-признаки из таблицы ниже | Шаблонные команды языков без отдельного разборщика |
| `loose` | Отдельные файлы без проектного манифеста | Срабатывает только если ничего проектного не найдено |

Файлы крупнее `project.max_kb` игнорируются; имена со спецсимволами исключаются.

---

## Автоопределение языков по файлам-признакам и `loose`-файлам

Отдельные файлы (`*.sh`, `*.py`, `*.c` и др.) попадают в список только при отсутствии более приоритетных команд проекта (до `loose_max = 100` файлов на шаблон). В пользовательских шаблонах команд доступны подстановки `{file}` (до 6 файлов), `{stem}` и `{name}` (имя текущей папки).

| Язык / стек | Файлы-признаки | Предлагаемые команды |
|---|---|---|
| Python | `manage.py`, `requirements.txt`, `Pipfile`, `uv.lock`, `tox.ini`, `noxfile.py`, `pytest.ini`, `setup.py`, `environment.yml`, `pyproject.toml` | `python manage.py …`, `pip install -r`, `pipenv`, `uv sync`, `tox`, `nox`, `pytest`, задачи poe/pdm/poetry/hatch |
| JavaScript, TypeScript | `package.json`, `tsconfig.json`, `deno.json` | Сценарии менеджера, `npx tsc`, `deno task` |
| C, C++ | `CMakeLists.txt`, `meson.build`, `conanfile.*`, `*.c`, `*.cpp`, `*.cc`, `Makefile` | `cmake`, `ctest`, `meson`, `conan`, `gcc`, `g++` |
| Java, Kotlin, Scala | `pom.xml`, `build.gradle(.kts)`, `gradlew`, `*.java`, `*.kt`, `build.sbt`, `build.sc`, `project.scala` | `mvn`, `gradle`, `./gradlew`, `javac`, `kotlinc`, `sbt`, `mill`, `scala-cli` |
| C# / F# | `*.sln`, `*.csproj`, `*.fsproj` | `dotnet build`, `test`, `run --project` |
| Go | `go.mod`, `cmd/*`, `Taskfile`, `go.work`, `.goreleaser.yaml` | `go build/test/run/vet/fmt`, `mod tidy`, `task`, `goreleaser` |
| Rust | `Cargo.toml`, `.cargo/config.toml` | См. разборщик `cargo` |
| Swift, Objective-C | `Package.swift`, `*.xcodeproj`, `*.swift`, `*.m` с `#import` | `swift`, `xcodebuild -list`, `swiftc`, `clang -framework Foundation` |
| PHP | `composer.json`, `artisan`, `phpunit.xml`, `*.php` | `composer run`, `php artisan …`, `phpunit`, `php {file}` |
| Ruby | `Gemfile`, `Rakefile`, `bin/rails`, `*.gemspec`, `*.rb` | `bundle`, `rake`, `bin/rails …`, `gem build`, `ruby {file}` |
| Dart, Flutter | `pubspec.yaml` | `dart …` или `flutter …` |
| R | `DESCRIPTION`, `renv.lock`, `*.R`, `*.Rmd` | `R CMD build/check`, `Rscript`, `renv::restore()` |
| Lua | `*.rockspec`, `.busted`, `*.lua` | `luarocks`, `busted`, `lua {file}` |
| Shell | `*.sh`, `*.bash` | `bash {file}`, `shellcheck {file}` |
| MATLAB | `*.m` без Objective-C | `matlab -batch`, `octave-cli` |
| Julia | `Project.toml`, `*.jl` | `Pkg.instantiate()`, `Pkg.test()`, `julia {file}` |
| Zig | `build.zig` | `zig build`, `run`, `test` |
| Perl | `Makefile.PL`, `cpanfile`, `dist.ini`, `*.pl` | `perl Makefile.PL`, `cpanm`, `dzil`, `perl {file}` |
| Haskell | `*.cabal`, `stack.yaml`, `*.hs` | `cabal`, `stack`, `runghc` |
| Solidity | `foundry.toml`, `hardhat.config.*`, `truffle-config.js`, `*.sol` | `forge`, `hardhat`, `truffle`, `solc` |
| Assembly | `*.asm`, `*.s`, `*.S` | `nasm` + `ld`, `gcc` |
| Fortran | `fpm.toml`, `*.f90`, `*.f95`, `*.f` | `fpm`, `gfortran` |
| SQL | `*.sql`, `alembic.ini`, `flyway.conf`, `prisma/schema.prisma`, `sqlc.yaml` | `psql -f`, `alembic`, `flyway`, `prisma`, `sqlc` |
| Docker | `Dockerfile`, `Containerfile`, `compose.yaml`, `docker-bake.hcl` | `docker build -t {name} .`, `docker run`, `docker compose …`, `podman`, `buildx bake` |

---

## Параметры таблицы `project`

| Ключ | Тип | По умолчанию | Допустимые значения | Описание и взаимодействие |
|---|---|---|---|---|
| `project.parsers` | `string[]` | Все 9 встроенных | Имена парсеров | Активные разборщики и их порядок в выдаче. |
| `project.just` | `boolean` | `true` | `true`, `false` | Читать ли `justfile`. |
| `project.make` | `boolean` | `true` | `true`, `false` | Читать ли `Makefile`. |
| `project.npm` | `string` | `"auto"` | `"auto"`, `""` или команда (`"pnpm run"`) | Менеджер скриптов `package.json`; `"auto"` выбирает по lock-файлу, `""` отключает. |
| `project.task_run` | `string` | `"task"` | Имя команды | Чем запускать задачи `Taskfile.yml`. |
| `project.just_files` | `string[]` | `{ "justfile", "Justfile" }` | Список имён файлов | Имена файлов рецептов `just`. |
| `project.make_files` | `string[]` | `{ "Makefile", "GNUmakefile" }` | Список имён файлов | Имена файлов целей `make`. |
| `project.just_run` | `string` | `"just"` | Имя команды | Команда запуска `just`-рецептов. |
| `project.make_run` | `string` | `"make"` | Имя команды | Команда запуска `make`-целей. |
| `project.loose` | `table \| boolean` | Включено по таблице | — | Управление командами для одиночных файлов без манифеста. |
| `project.loose_max` | `integer` | `100` | `>= 0` | Максимум файлов на шаблон в режиме `loose`. |
| `project.hide_missing` | `boolean` | `true` | `true`, `false` | Скрывать команды утилит, не найденных в `$PATH`, `~/.cargo/bin`, `~/.local/bin`, `~/go/bin`. Если не найдено ни одной, показывается список недостающих бинарников. |
| `project.max_kb` | `integer` | `1024` | `>= 1` | Лимит размера разбираемого манифеста в КБ. |
| `project.files` | `table<string, string[]>` | Встроенная карта | Имя/шаблон файла → команды | Добавляет новые или заменяет встроенные команды по ключу. |
| `project.remote_programs` | `string[]` | `{ "ssh", "mosh-client", "telnet", "et" }` | Список процессов | Программы переднего плана, при которых локальный список команд проекта скрывается. |

---

## Быстрый переход по папкам (`j`)

Встроенная команда `j часть` (по аналогии с `zoxide`/`z`) мгновенно переводит текущую оболочку в наиболее часто посещаемую папку, подходящую под подстроку (можно несколько фрагментов: `j work api`).

- Имя команды задаётся ключом `native.jump` в [`native.md`](native.md) (по умолчанию `"j"`, пустая строка `""` отключает команду).
- Интерактивное окно выбора директорий также открывается по `Ctrl+Shift+G` (`jump_dir`).
- Если команда `j` уже определена в вашем shell (например плагином `zoxide`), DimaSter не перехватывает её.

---

## Готовые рецепты

### 1. Приоритет Cargo/Node/Make, явный `pnpm` и запуск Nim

```lua
return {
  project = {
    parsers = { "cargo", "node", "make" }, -- только эти и в таком порядке
    npm = "pnpm run",
    files = {
      ["*.nim"] = { "nim c -r {file}" },
      ["*.c"] = { "clang -O2 -o main *.c" }, -- заменяет встроенный шаблон для *.c
      ["pyproject.toml"] = { "pytest" },
    },
  },
}
```

---

## Диагностика и частые проблемы

| Проблема | Вероятная причина | Как исправить |
|---|---|---|
| По `Ctrl+Shift+R` открывается пустой список | Активен процесс из `remote_programs` (например `ssh`) либо ни один парсер не нашёл файлов проекта | Проверьте локальную папку и убедитесь, что вы не внутри удалённой сессии. |
| Ожидаемая команда `pytest` или `cargo` не показывается | Утилита не найдена в `PATH` и сработал фильтр `hide_missing = true` | Добавьте путь к тулчейну в `PATH` или временно задайте `project.hide_missing = false`. |
| Неверно определился `npm` вместо `yarn`/`pnpm` | В проекте несколько lock-файлов или не указано `packageManager` | Задайте явно `project = { npm = "pnpm run" }`. |

---

## Связанные документы

- [Интеграция и функции shell (`settings/native.md`)](native.md) — быстрый переход `j` (`native.jump`), дополнение и алиасы
- [Параметры истории директорий (`settings/tuning.md`)](tuning.md) — `tuning.history_dirs`
- [Горячие клавиши (`settings/keys.md`)](keys.md) — `project_commands` и `jump_dir`

# Команды проекта и переход по папкам

[← к оглавлению](../README.md)

`Ctrl+Shift+R` (действие `project_commands`) показывает команды для текущей папки. `Enter` выполняет, `Shift+Enter` только вставляет. Файлы лишь читаются, ничего не запускается.

**По SSH список пуст.** Терминал читает только локальные файлы, поэтому, пока на переднем плане `ssh`, `mosh-client`, `telnet` или `et`, команды локальной папки не предлагаются. Свой список: `project = { remote_programs = { "ssh", "kubectl" } }`; пустой список отключает проверку.

![Команды проекта](../../../assets/screenshots/project-commands.webp)

## Что понимает

Каждый формат читает свой разборщик, ошибка в одном файле не мешает остальным.

| Разборщик | Файлы | Что показывает |
|---|---|---|
| `just` | `justfile` | рецепты, в том числе с параметрами по умолчанию; закрытые (`_имя`, `[private]`) скрыты |
| `make` | `Makefile`, `GNUmakefile` | цели; шаблоны (`%.o`), переменные и `.PHONY` пропускаются |
| `node` | `package.json`, `composer.json`, `deno.json`, `deno.jsonc` | сценарии; `pre`/`post` у существующих сценариев скрыты; менеджер по полю `packageManager`, затем по lock-файлу: npm, yarn, pnpm, bun |
| `cargo` | `Cargo.toml`, `.cargo/config.toml` | `build`, `test`, `run`, бинарники (`--bin`), примеры (`--example`), пакеты рабочего пространства (`-p`), `clippy`, `fmt`, свои `[alias]` |
| `go` | `go.mod` | `build`, `test`, `vet`, `fmt`, `mod tidy`; `go run .` только при `package main` в корне, `go run ./cmd/имя` для каждой программы |
| `task` | `Taskfile.yml`, `.yaml`, `.dist.yml` | задачи; внутренние (`internal: true`) скрыты |
| `python` | `pyproject.toml` | задачи poe, pdm, poetry и окружений hatch |
| `compose` | `compose.yaml`, `docker-compose.yml` | `up`, `down`, `logs`, `build`, `ps` и действия по каждому сервису |
| `ruby` | `Rakefile`, `bin/rails` | задачи rake, команды Rails |
| `dart` | `pubspec.yaml` | Dart или Flutter, по зависимостям |
| `matlab` | `*.m` | MATLAB (Octave) или Objective-C по содержимому файла |
| `markers` | файлы-признаки из таблицы ниже | команды языков без своего разборщика |
| `loose` | отдельные файлы без проекта | только если больше ничего не найдено |

Файлы крупнее `max_kb` не читаются, имена с лишними знаками в список не попадают.

## Языки

Кроме разборщиков выше, команды дают файлы-признаки. Отдельные файлы без проекта (`*.sh`, `*.py`, `*.c` и подобные) показываются, только если в папке не нашлось ни одной команды проекта, по одной команде на файл, до `loose_max` (100) файлов на шаблон: папка со скриптами показывает все скрипты. Ключ с `*` — шаблон имён в корне папки: `*.c` находит все `.c`. В командах `{file}` и `{stem}` подставляются по каждому найденному файлу (до шести), `{name}` — имя папки проекта. Имена с пробелами и спецзнаками в команды не попадают.

| Язык | Что находит | Команды |
|---|---|---|
| Python | `manage.py`, `requirements.txt`, `Pipfile`, `uv.lock`, `tox.ini`, `noxfile.py`, `pytest.ini`, `setup.py`, `environment.yml`, `pyproject.toml` | `python manage.py …`, `pip install -r`, `pipenv`, `uv sync`, `tox`, `nox`, `pytest`, задачи poe/pdm/poetry/hatch |
| JavaScript, TypeScript | `package.json`, `tsconfig.json`, `deno.json` | сценарии менеджера, `npx tsc`, `deno task` |
| C, C++ | `CMakeLists.txt`, `meson.build`, `conanfile.*`, `*.c`, `*.cpp`, `*.cc`, Makefile | `cmake`, `ctest`, `meson`, `conan`, `gcc`, `g++` |
| Java, Kotlin, Scala | `pom.xml`, `build.gradle(.kts)`, `gradlew`, `*.java`, `*.kt`, `build.sbt`, `build.sc`, `project.scala` | `mvn`, `gradle`, `./gradlew`, `javac`, `kotlinc`, `sbt`, `mill`, `scala-cli` |
| C# | `*.sln`, `*.csproj`, `*.fsproj` | `dotnet build`, `test`, `run --project` |
| Go | `go.mod`, `cmd/*`, `Taskfile`, `go.work`, `.goreleaser.yaml` | `go build/test/run/vet/fmt`, `mod tidy`, `task`, `goreleaser` |
| Rust | `Cargo.toml`, `.cargo/config.toml` | см. таблицу разборщиков |
| Swift, Objective-C | `Package.swift`, `*.xcodeproj`, `*.swift`, `*.m` с `#import` | `swift`, `xcodebuild -list`, `swiftc`, `clang -framework Foundation` |
| PHP | `composer.json`, `artisan`, `phpunit.xml`, `*.php` | `composer run`, `php artisan …`, `phpunit`, `php файл` |
| Ruby | `Gemfile`, `Rakefile`, `bin/rails`, `*.gemspec`, `*.rb` | `bundle`, `rake задача`, `bin/rails …`, `gem build`, `ruby файл` |
| Dart, Flutter | `pubspec.yaml` | `dart …` или `flutter …` по зависимостям |
| R | `DESCRIPTION`, `renv.lock`, `*.R`, `*.Rmd` | `R CMD build/check`, `Rscript`, `renv::restore()` |
| Lua | `*.rockspec`, `.busted`, `*.lua` | `luarocks`, `busted`, `lua файл` |
| Shell | `*.sh`, `*.bash` | `bash файл`, `shellcheck файл` |
| MATLAB | `*.m` без Objective-C | `matlab -batch`, `octave-cli` |
| Julia | `Project.toml`, `*.jl` | `Pkg.instantiate()`, `Pkg.test()`, `julia файл` |
| Zig | `build.zig` | `zig build`, `run`, `test` |
| Perl | `Makefile.PL`, `cpanfile`, `dist.ini`, `*.pl` | `perl Makefile.PL`, `cpanm`, `dzil`, `perl файл` |
| Haskell | `*.cabal`, `stack.yaml`, `*.hs` | `cabal`, `stack`, `runghc` |
| Solidity | `foundry.toml`, `hardhat.config.*`, `truffle-config.js`, `*.sol` | `forge`, `hardhat`, `truffle`, `solc` |
| Assembly | `*.asm`, `*.s`, `*.S` | `nasm` + `ld`, `gcc` |
| Fortran | `fpm.toml`, `*.f90`, `*.f95`, `*.f` | `fpm`, `gfortran` |
| SQL | `*.sql`, `alembic.ini`, `flyway.conf`, `prisma/schema.prisma`, `sqlc.yaml` | `psql -f`, `alembic`, `flyway`, `prisma`, `sqlc` |
| Docker | `Dockerfile`, `Containerfile`, `compose.yaml`, `docker-bake.hcl` | `docker build -t имя-папки .`, `docker run`, `docker compose …`, `podman`, `buildx bake` |

Своё добавляется и заменяет встроенное по ключу:

```lua
return {
  project = {
    files = {
      ["*.nim"] = { "nim c -r {file}" },
      ["*.c"] = { "clang -O2 -o main *.c" },    -- заменяет встроенное
    },
  },
}
```

## Таблица `project`

| Ключ | Что делает | По умолчанию |
|---|---|---|
| `parsers` | какие разборщики работают и в каком порядке | все девять |
| `just`, `make` | читать `justfile` и `Makefile` | `true` |
| `npm` | чем запускать сценарии `package.json`: `"auto"` — менеджер сам, `""` — не читать, своё (`"pnpm run"`) | `"auto"` |
| `task_run` | чем запускать задачи Taskfile | `"task"` |
| `just_files`, `make_files` | имена файлов рецептов и целей | стандартные |
| `just_run`, `make_run` | чем их запускать | `"just"`, `"make"` |
| `loose`, `loose_max` | отдельные файлы без проекта и сколько файлов по шаблону получают команды | см. «Языки», `100` |
| `hide_missing` | не показывать команды программ, которых нет в системе (`PATH`, `~/.cargo/bin`, `~/.local/bin`, `~/go/bin` и другие обычные места); если нет ни одной, список называет недостающие | `true` |
| `max_kb` | файлы крупнее не читаются | `1024` |
| `files` | файл или шаблон имён → список команд; свои дополняют и заменяют встроенные | см. «Языки» |

```lua
return {
  project = {
    parsers = { "cargo", "node", "make" },   -- только эти и в таком порядке
    npm = "pnpm run",
    files = { ["pyproject.toml"] = { "pytest" } },
  },
}
```

## Переход по части имени

`j часть` переходит в самую частую папку, подходящую под запрос: `j term`. Можно несколько частей. Имя команды задаёт `native.jump` (по умолчанию `"j"`, `""` — не заводить). Если команда с таким именем уже есть, она не меняется.

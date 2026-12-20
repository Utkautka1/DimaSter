# DimaSter: диаграммы

Обновлено: 2026-12-20 — добавлены крейты `dimaster-prompt` и `dimaster-history`, а также сгруппированы по смысловым подпапкам модули `dimaster-data`, `dimaster-docker`, `dimaster-font`, `dimaster-top`, `dimaster-view` и `dimaster-vt` (релиз 2.1.0).

## Зависимости крейтов

```mermaid
graph TD
    app[dimaster] --> grid[dimaster-grid]
    app --> render[dimaster-render]
    app --> font[dimaster-font]
    render --> grid
    render --> font
    font --> image[dimaster-image]
    app --> config[dimaster-config]
    grid --> image
    app --> image
    image -.-> ffmpeg
    app --> i18n[dimaster-i18n]
    config --> i18n
    grid --> i18n
    font --> i18n
    render --> i18n
    app --> pty[dimaster-pty]
    app --> access[dimaster-access]
    access -.-> accesskit
    app --> view[dimaster-view]
    app --> prompt[dimaster-prompt]
    prompt --> config
    app --> history[dimaster-history]
    history --> config
    view --> data[dimaster-data]
    view --> config
    view --> i18n
    view --> image
    app --> data
    grid --> vt[dimaster-vt]
```

## Структура модулей крейтов

```mermaid
flowchart LR
    config["dimaster-config"] --> settings["settings — загрузка и проверка конфигурации"]
    config --> appearance["appearance — темы, UI, окно и параметры рендера"]
    config --> features["features — инструменты и прикладные настройки"]
    config --> integrations["integrations — плагины, импорт, проекты и scaffold"]

    grid["dimaster-grid"] --> parser["parser — команды, режимы, OSC/CSI"]
    grid --> state["state — экран, ячейки, история и выделение"]
    grid --> graphics["graphics — изображения и размещение"]

    render["dimaster-render"] --> backend["backend"]
    backend --> cpu["cpu — растеризация и вывод"]
    backend --> gpu["gpu — pipeline, текстуры и шейдеры (feature gpu)"]
    render --> scene["scene — геометрия и сборка кадра"]
    render --> text["text — шейпинг, BiDi и атлас глифов"]

    prompt["dimaster-prompt"] --> pcfg["config — defaults, Lua ui/prompt.lua, fallback starship.toml"]
    prompt --> pmod["modules — identity, git, languages"]
    prompt --> pren["render — ansi, pill, format"]
    prompt --> psh["shell — init-скрипты zsh/bash/fish"]

    history["dimaster-history"] --> hcfg["config — FilterMode, ListOrder, SearchMode, Lua ui/history.lua"]
    history --> hst["store — SQLite, Atuin/zsh import, dedupe, PTY output"]
    history --> htui["tui — Search, Inspect (Runs/Session/Stats), Output"]
    history --> hsh["shell — init-скрипты zsh/bash/fish (Ctrl+R, ↑)"]

    data["dimaster-data"] --> dmod["model — error, format, limit, rows, table"]
    data --> dfmt["formats — columnar, delimited, excel, fwf, json, logfmt, markup"]
    data --> dst["storage — database, leveldb"]

    docker["dimaster-docker"] --> dkcore["core — actions, kind, logs, process, timing"]
    docker --> dkrem["remote — host, mux, tunnel, worker"]
    docker --> dkui["ui — app, keys, render, terminal"]

    font["dimaster-font"] --> fdisc["discover — discover, system"]
    font --> frast["raster — color, colr, raster, sprite"]
    font --> fsh["shape — shape"]

    top["dimaster-top"] --> tcol["collect — process, rows, system"]
    top --> tui["ui — actions, app, details, keys, panels, render, terminal"]

    view["dimaster-view"] --> vdata["data — command, fuzzy, plot, remote, sheet"]
    view --> vui["ui — app, keys, render, terminal"]

    vt["dimaster-vt"] --> vtp["parse — params, parser, strings, utf8"]
    vt --> vts["sink — perform"]
```

Внешний Rust API этих крейтов остаётся доступен через прежние корневые пути. Внутренние файлы сгруппированы по области ответственности; перенос не требует от вызывающих крейтов менять `dimaster_config::…`, `dimaster_grid::…` или `dimaster_render::…`.

## Классы

```mermaid
classDiagram
    class Parser { +advance(perform, bytes) usize }
    class Perform {
        +paused() bool
        <<trait>>
        print(ch)
        execute(byte)
        esc(seq)
        csi(seq)
        osc(data)
        dcs(seq, data)
        apc(data)
    }
    class Sequence { params; intermediates; action }
    class Params { +groups() +get_or(index, default) }
    class Terminal {
        +advance_part(bytes) SlowImage
        +finish_image(decoded)
        +advance(bytes)
        +resize(size)
        +take_reply()
        +text()
    }
    class State { screen; other; cursor; modes; tabs; title; cwd }
    class Screen { +rows() +history() }
    class Row { cells; wrapped; mark }
    class Cell { ch; extra; style }
    class Style { fg; bg; flags }
    class Cursor { row; col; style }
    class Modes { mouse; synchronized; cursor_shape }
    class KeyboardStack { +current(alternate) }
    class Selection { kind; anchor; head }
    class Span { +contains(line, col) }
    class Selecting { selection; clicks }
    class Clipboard { +set(target, text) +get(target) }
    class Viewport { scroll; selection }
    View *-- Selecting
    View *-- Clipboard
    Selecting o-- Selection
    Terminal ..> Span : span(selection)
    Renderer ..> Viewport
    Viewport o-- Span
    class DefaultColors { foreground; background }
    class Pointer { cell; held }
    State *-- KeyboardStack
    State *-- DefaultColors
    View *-- Pointer
    class Pty { +spawn(command, size) +resize(size) +wait() }
    class App { +resumed() +window_event() +about_to_wait() }
    class View { +start_when_settled() +read_output() +draw() +resize() +key() }
    class Session { +spawn(launch, size, output) +send(bytes) +resize(size) }
    class Held { +acquire() +release() +share() }
    class Signals { +raise() +close() +take() }
    View *-- Held
    Held o-- Terminal
    Session ..> Signals
    class Renderer { +cpu() +gpu() +has_gpu() +is_gpu() +set_custom_renderer() +set_appearance() +resize() +prepare(term, fonts, view) +present() }
    class Builder { +build(term, scroll) }
    class Atlas { +get(fonts, key) +clear() }
    class Pipeline { +ensure_atlas_size(device, side) +upload(queue, upload) }
    class FontSystem { +new(size) +metrics() +set_size(size) +set_features(list) +shape(text, bold, italic) +glyph(id, cells) }
    class ColrPainter { +outline_glyph() +paint() +push_clip() +push_layer() }
    class ShapedGlyph { id; cluster; x; y }
    class Run { text; cells; color }
    class Image { width; height; pixels }
    class Animation { width; height; frames; +frame_at(elapsed) +frame_at_limit(elapsed, loops) }
    class Store { +picture(animation) +keep(id, picture) +put_virtual() +get_virtual() +trim() }
    class SlowImage { +decode() DecodedImage }
    State o-- SlowImage : deferred
    class Picture { serial; animation; started; generation; playback }
    class Placement { col; cols; rows; picture; crop; under_text }
    class VirtualPlacement { picture; cols; rows }
    class Row { cells; extras; wrapped; mark; images; has_wide }
    class Cell { ch; style }
    class Textures { +prepare(images) +get(image) }
    State *-- Store
    Store *-- VirtualPlacement
    Screen *-- Row
    Row *-- Placement
    Placement --> Picture
    VirtualPlacement --> Picture
    Picture *-- Animation
    Gpu *-- Textures
    FontSystem ..> ColrPainter : COLR v0/v1
    class Config { font; theme; padding; cursor; scrollback; shell; keys }
    class Theme { foreground; background; cursor; selection; ansi }
    class Source { +apply(config_home, config) }
    class Appearance { colors; padding; rtl }
    Config *-- Theme
    Config *-- Binding
    Source ..> Config
    View *-- Config
    class AssistStore { commands; dirs; +record_command() +bump_dir() +best_suggestion() }
    class Picker { kind; items; query; +matches() }
    View *-- AssistStore
    class Mode { Normal; Search; Vi; Palette; Hint; History; Picker; Minimap; Paste; CloseConfirm }
    class PasteConfirm { text; reason }
    class Animator { +tick(target, effects) +next_frame() }
    class WindowConfig { decorations; opacity; blur; background_image; shader; shader_bg; shader_animate }
    class Effects { cursor_blink; cursor_animation; cursor_trail; smooth_scroll }
    class Label { x; y; text; color }
    View *-- Mode
    View *-- Animator
    Config *-- WindowConfig
    Config *-- Effects
    View ..> Label
    class Plugins { +load(directory) +emit(event) +run(command) +eval(code) +commands() }
    class SpawnManager { +spawn(req) +cancel(id) +finish(id) }
    View *-- SpawnManager
    class Server { path }
    class Request { args; reply }
    class Saved { cwd; lines }
    class Launch { args; term_name; directory; socket }
    View *-- Plugins
    class Commands { options; input_start; running; history }
    class CommandCache { bins; +highlight_input(term, palette) }
    View *-- CommandCache
    class Links { uris; free; +uri(number) +sweep(used) }
    State *-- Links
    class Finished { command; exit; duration; output }
    class SmartOptions { ok; empty; errors; search_tools }
    class Assist { glow_since; typed }
    class Rect { x; y; width; height; color }
    class Hints { targets; typed }
    class History { entries; selected }
    State *-- Commands
    Commands *-- Finished
    Commands *-- SmartOptions
    class Help { enabled; duration; welcome; typo; denied; skip; managers }
    View ..> Help : help_with(Finished)
    class Tuning { timings; limits; hint_letters; pairs; suggest_keys; sizes }
    class DockerTiming { query; action; ssh_persist; tunnel }
    View ..> Tuning
    class Native { history_search; complete; abbreviations; aliases; flag_sources; flags }
    class ShellCommands { jump; trash; archive; system_tools; pretty; explore; examples }
    class BuiltInBackgrounds { +seed(directory) }
    class Icons { +rects(path, center, color, look) }
    class Migrate { +migrate(directory) }
    Migrate ..> Source : раскладка по settings/, ui/, tools/ + backups/legacy/
    class PaletteLayout { sections; hide; titles; descriptions; icons; rest; show_keys }
    class PaletteMenu { +build(config, plugins) +render(entries, selected, layout) }
    PaletteMenu --> PaletteLayout
    class Guard { enabled; strict; rules; disabled; prompt }
    class PasteGuard { +dangers(text, guard) }
    PasteGuard --> Guard
    class ViewOutput { enabled; max_kb; keep; gap }
    class ViewOutputMenu { +view_output() +detect(text) +save() }
    ViewOutputMenu --> ViewOutput
    class Editing { editor; extensions; extra_dirs; skip; binds_file; reload_delay_ms; labels }
    class ConfigWatch { +start(changed) +tune(editing) }
    class ConfigFiles { +list(root, editing) }
    class Binds { +rebind(path, action, old, new) +reset(path) +literal(path) }
    class SettingsMenu { +open_config_files() +open_binds() +capture_bind() +announce_reload() }
    SettingsMenu ..> Action : включает CommandPalette в список переназначения
    SettingsMenu ..> ConfigFiles
    SettingsMenu ..> Binds
    SettingsMenu --> Editing
    ConfigWatch --> Editing
    class Monitor { command; interval_ms; panels; columns; sort; tree; keys; colors }
    class TopApp { +refresh() +arrange() +press(key) }
    class TopSystem { cpus; memory; swap; network; disk_io; battery }
    class TopProcess { pid; parent; user; memory; cpu; command }
    class TopActions { +tag() +ask(signal) +send() +renice(step) }
    class TopDetails { +lines(process, user) }
    TopApp ..> TopActions
    TopApp ..> TopDetails
    TopApp --> Monitor
    TopApp o-- TopSystem
    TopApp o-- TopProcess
    class IconStyle { size; line; round; backdrop_size; backdrop_radius; backdrop_opacity; backdrop_color }
    TitleBar ..> Icons : SVG buttons
    Icons ..> IconStyle
    class CompleteWords { +split(input) }
    Native ..> CompleteWords : Tab
    class Markup { +render(paint, text) }
    class MarkupHtml { +readable(line) }
    class MarkupTable { +render(paint, rows) }
    Markup ..> MarkupHtml : HTML, links
    Markup ..> MarkupTable : tables
    class Files { list; show; changes; examples; pages; find; search; tree; depth; line_numbers; icons; styles; comments; keywords }
    class Tools { trash; unpack; pack; unpackers; packers; disks; usage; processes; rows }
    class Project { just; make; npm; files }
    class Vim { keys; list_down; list_up; +action(press) }
    class Walk { prefix; index; shown; found }
    View ..> Native
    Assist *-- Walk
    class Limit { name; default; min; max; risk; +get() +set(value) }
    View ..> Limit : apply(Config.limits)
    View *-- Assist
    class Status { target; facts; line }
    class Sampler { versions; previous; ticks; +sample(target) }
    class Ticks { total; busy }
    Sampler *-- Ticks : system, /proc
    class StatusLine { left; center; right }
    class Segment { text; color; background; rounded }
    class Minimap { origin }
    View *-- Status
    class StatusBar { style; rows }
    class Ui { panel; title; palette; history; marks; scrollbar; minimap; monitor; texts }
    class CursorLook { thickness; width; height; radius; opacity; speed; linear; trail }
    Config *-- Ui
    Config *-- CursorLook
    class Drawn { rects; labels }
    class Style { id; title; literal; scene; shade }
    class Look { style; plain; picture }
    class Choice { style; photo; +layers(skin) }
    class Photo { name; base; +loaded() }
    class Loaded { theme; picture; shade }
    View *-- Look
    Look ..> Choice
    Choice --> Style
    Choice --> Photo : own background
    Photo *-- Loaded
    Style ..> Scene : background
    class Skin { name; theme }
    class Skins { names; query; selected; saved; +press() +click(row) }
    Skins ..> Config : оформление с пользовательскими биндами и плагинами
    View ..> Skins : gallery
    Skins ..> Skin
    class Picker { kind; items; values; query; +press() }
    class Snippet { name; command }
    Config *-- Snippet
    View ..> Picker : SSH, Docker, snippets
    class Hooks { keys; timers; overrides }
    View *-- Hooks
    Plugins ..> Hooks : bind, every, set
    class Notice { shown; +expires(now) }
    View *-- Notice
    class Layout { lines; logo; image; random; picture; logo_width }
    class PictureStyle { width; height; fit; position; gap; border }
    Layout *-- PictureStyle
    class Shape { <<enum>> Rect; Line; Polygon; Text }
    Plugins ..> Shape : draw.lua
    class Binding { chords; actions; unconsumed; performable; table }
    class Action { <<enum>> CommandPalette; RebindKeys }
    Binding --> Action : действия бинда
    class KeyState { pending; tables; +find(bindings, pressed) }
    class ModTracker { held; clean_press; last_tap; pending; +on_event() +take_expired() }
    View *-- KeyState
    View *-- ModTracker
    class Policy { title; colors; cursor_shape; pointer_shape; progress }
    class Programs
    class Bell { flash; attention; notify; command }
    Config *-- Programs
    Config *-- Bell
    Programs ..> Policy
    View ..> Drawn
    class BarStyle { top; margin; padding; background; radius; opacity }
    StatusBar *-- BarStyle
    Status *-- StatusBar
    Status ..> Sampler : отдельный поток
    Status *-- StatusLine
    StatusLine *-- Segment
    Plugins ..> StatusLine
    View ..> Rect
    class Layout { lines; logo; image; logo_width }
    class ColorOverrides { palette; foreground; background; cursor }
    State *-- ColorOverrides
    App *-- Server
    Server ..> Request
    Request ..> View
    View ..> Saved
    Session ..> Launch
    Terminal ..> Match : search / link_at
    Renderer *-- Appearance
    FontSystem ..> ShapedGlyph
    FontSystem ..> Image : decode_png
    Builder --> Run
    class Outline { +rasterize() Bitmap }

    App *-- View
    View *-- Terminal
    View *-- Session
    View *-- Renderer
    View *-- FontSystem
    Session *-- Pty
    Renderer *-- Scene
    Renderer *-- Gpu
    Renderer *-- Cpu
    Scene *-- Atlas
    Cpu ..> Canvas
    Cpu *-- Damage
    Cpu *-- Target
    Cpu o-- LuaFrameRenderer : renderers/*.lua
    Target <|.. Shm : Wayland wl_shm + memfd
    Target <|.. X11Surface : libX11 XPutImage
    class LuaFrameRenderer { +render(frame, background, quads) }
    class CustomShaders { +set(post, bg, animate) +draw_bg() +draw_post() }
    class ShaderParams { resolution; time; opacity; background }
    Gpu *-- Pipeline
    Gpu *-- CustomShaders
    CustomShaders ..> ShaderParams
    Scene ..> Builder
    Builder --> Atlas
    Builder --> FontSystem
    FontSystem ..> Outline

    Terminal *-- Parser
    Terminal *-- State
    Parser ..> Perform
    Perform ..> Sequence
    Sequence --> Params
    State ..|> Perform
    State *-- "2" Screen
    State *-- Cursor
    State *-- Modes
    Screen *-- Row
    Row *-- Cell
    Cell *-- Style
```

## Просмотр таблиц

```mermaid
classDiagram
    class Database { +load(path) +query(sql) +table(name) +set_limits(limits) +open_table(name) +open(sql) +fetch(rows, indexes) +scan(rows, visit) +close(rows) }
    class Rows { columns; len; source }
    Database ..> Rows
    class Limits { time; bytes }
    class Watchdog { +start(connection, time) }
    Database *-- Limits
    Database ..> Watchdog : query
    class Table { name; columns; rows }
    class App { sheets; active; mode; +press(key) }
    class Sheet { sql; data; sample; columns; found; +search() +apply() +page() }
    class Viewer { settings; +columns() +cell() +status() }
    class Plot { Histogram; Scatter }
    class Server { requests }
    App --> Plot
    Server ..> App : dimaster view --send
    App *-- Database
    App *-- Sheet
    App --> Viewer : view.lua
    Sheet --> Rows
    Database ..> Table
```

## Поток данных

```mermaid
sequenceDiagram
    participant W as окно (platform: Wayland/X11)
    participant V as View
    participant S as Session
    participant T as Terminal
    participant R as Renderer
    W->>V: клавиша
    V->>S: байты в shell
    S-->>V: Wake и вывод
    V->>T: advance(bytes)
    T-->>S: take_reply()
    V->>R: draw(term)
```

## Слои настроек

```mermaid
graph LR
    init[init.lua] --> layers[lib/layers.lua] --> merge[lib/merge.lua]
    layers --> s[settings/*] --> p[profiles/*] --> h[hosts/*] --> l[local.lua]
    skin[слой оформления] --> binds[settings/binds.lua] --> plugins[переопределения плагинов]
```

## Управление из CLI

```mermaid
sequenceDiagram
    participant C as dimaster ctl
    participant S as поток сокета
    participant V as View
    C->>S: аргументы через NUL
    S->>V: Wake::Remote(Request)
    V-->>S: результат
    S-->>C: ok / err и текст
```

## Интеграция с shell

```mermaid
sequenceDiagram
    participant S as zsh / bash / fish
    participant T as Terminal
    participant V as View
    S->>T: OSC 133 A (приглашение)
    S->>T: OSC 633 E команда, 133 C
    S->>T: вывод
    S->>T: OSC 133 D код
    T->>T: подсказка, снимок вывода
    V->>T: completed_commands()
    V->>V: свечение, уведомление, событие плагинам
```

## Потоки

```mermaid
sequenceDiagram
    participant R as поток разбора
    participant T as Terminal (Mutex)
    participant W as поток окна
    R->>T: lock, advance(порция), unlock
    R-->>W: Wake (один на пачку)
    W->>T: lock на время событий
    W->>W: собрать кадр
    W->>T: unlock
    W->>W: показать кадр (ждёт монитор)
```

## Контейнеры (dimaster-docker)

```mermaid
classDiagram
    class App { items; stats; kind; mode; +press(key) +poll() +act(action) }
    class Worker { +start(period, stats) +watch(target) +run(host, args, show) }
    class Host { <<enum>> Local; Ssh; +command(args) }
    class Kind { <<enum>> +list_args() +parse(output) +columns() }
    class Task { <<enum>> Run; Show; Follow; Attach }
    class Tail { lines; +start(command) +poll() }
    class Tunnel { <<enum>> Open; Failed }
    class Mux { +path() }
    Host ..> Tunnel : ensure, socket
    Host ..> Mux : без туннеля
    class Docker { settings; view }
    App *-- Worker
    App *-- Docker
    Docker *-- DockerSettings
    Docker *-- Viewer
    App --> Host
    App --> Kind
    App ..> Task : actions
    App o-- Tail : логи
    Worker ..> Host
    Worker ..> Kind
```

## Модули бинарника (dimaster)

```mermaid
flowchart TB
    main["main.rs"] --> app["app — окно, сессия, view"]
    main --> platform["platform — Wayland xdg-shell/viewporter/fractional_scale, X11 libX11/XIM/Xft.dpi, XKB, EventLoop"]
    main --> commands["commands — CLI-утилиты"]
    main --> integration["integration — shell, host, remote, плагины"]
    main --> storage["storage — настройки, история, watch"]
    app --> platform
    app --> ui["ui — сцена, виджеты, фото"]
    app --> input["input — клавиатура, мышь, буфер"]
    app --> modes["modes — vi, палитра, поиск, лаунчер"]
    app --> assist["assist — подсказки, датчики, статус"]
    assist --> project["project — детекторы проектов"]
    integration -.-> dimaster_config["dimaster-config — Plugins, TopLua, ToolsLua, UserStyle"]
```

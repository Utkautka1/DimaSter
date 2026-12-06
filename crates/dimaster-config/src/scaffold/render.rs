//! Генерация файлов со значениями.

use dimaster_i18n::tr;
use dimaster_limits::{ALL, Limit};
use std::fmt::Write;
use std::path::Path;

use crate::color::format_color;
use crate::{Chord, Config, Help, Native, Smart, Theme, Tuning};

// строка Lua: экранируются только символы, ломающие литерал
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' | '\\' => out.extend(['\\', ch]),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out + "\""
}

const LUA_KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

fn lua_key(key: &str) -> String {
    let bare = !key.is_empty()
        && !key.as_bytes()[0].is_ascii_digit()
        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !LUA_KEYWORDS.contains(&key);
    match bare {
        true => key.to_owned(),
        false => format!("[{}]", quote(key)),
    }
}

fn path(value: &Path) -> String {
    quote(&value.to_string_lossy())
}

fn list<T>(items: &[T], render: impl Fn(&T) -> String) -> String {
    let parts: Vec<_> = items.iter().map(render).collect();
    format!("{{ {} }}", parts.join(", "))
}

pub(super) fn theme(theme: &Theme) -> String {
    let hex = |c: u32| quote(&format_color(c));
    let mut out = format!(
        "-- Цвета, перенесённые из другого терминала.\nreturn {{\n  foreground = {},\n  \
         background = {},\n  cursor = {},\n  selection = {},\n",
        hex(theme.foreground),
        hex(theme.background),
        hex(theme.cursor),
        hex(theme.selection),
    );
    if let Some(color) = theme.selection_text {
        let _ = writeln!(out, "  selection_text = {},", hex(color));
    }
    let ansi = |range: &[u32]| range.iter().map(|&c| hex(c)).collect::<Vec<_>>().join(", ");
    let _ = write!(
        out,
        "  ansi = {{\n    {},\n    {},\n  }},\n}}\n",
        ansi(&theme.ansi[..8]),
        ansi(&theme.ansi[8..])
    );
    out
}

pub(super) fn appearance(config: &Config) -> String {
    let theme = match config.theme == Theme::default() {
        true => "  -- theme = \"nord\", -- или catppuccin-mocha, gruvbox-dark, themes/<имя>.lua\n",
        false => "  theme = \"imported\",\n",
    };
    let (x, y) = config.padding;
    format!(
        "-- Цвета, отступы и курсор.\nreturn {{\n{theme}  -- colors = {{ background = \"#101010\" }},\n  \
         padding = {{ x = {x}, y = {y} }},\n  minimum_contrast = {},\n  cursor = {},\n}}\n",
        config.minimum_contrast,
        cursor(config),
    )
}

// только форма — строкой; изменённый вид курсора — таблицей
fn cursor(config: &Config) -> String {
    let (shape, look) = (quote(config.cursor.name()), config.cursor_look);
    if look == crate::CursorLook::default() {
        return shape;
    }
    format!(
        "{{ shape = {shape}, pulse = {}, pulse_period = {}, pulse_min = {}, thickness = {}, height = {} }}",
        look.pulse, look.pulse_period, look.pulse_min, look.thickness, look.height
    )
}

// отдельные шрифты начертаний или пример в комментарии
fn style_families(config: &Config) -> String {
    let keys = ["bold", "italic", "bold_italic"];
    keys.iter()
        .zip(&config.font_styles)
        .map(|(key, family)| match family {
            Some(name) => format!("    {key} = {},\n", quote(name)),
            None => format!("    -- {key} = \"Victor Mono\",\n"),
        })
        .collect()
}

// подбор кегля под узкое окно
fn fitting(config: &Config) -> String {
    format!(
        "    fit_columns = {},\n    fit_min_size = {},\n",
        config.fit_columns, config.fit_min_size,
    )
}

pub(super) fn font(config: &Config) -> String {
    let family = match &config.font_family {
        Some(name) => format!("family = {},", quote(name)),
        None => "-- family = \"JetBrainsMono Nerd Font\",".to_owned(),
    };
    format!(
        "-- Шрифт. size — в пунктах, dirs — свои каталоги со шрифтами.\nreturn {{\n  font = {{\n    \
         {family}\n{}    size = {},\n{}    line_height = {},\n    ligatures = {},\n    \
         features = {},\n    dirs = {},\n  }},\n}}\n",
        style_families(config),
        config.font_size,
        fitting(config),
        config.line_height,
        config.ligatures,
        list(&config.font_features, |f| quote(f)),
        list(&config.font_dirs, |d| path(d)),
    )
}

// необязательное число или закомментированный пример
fn optional(key: &str, value: Option<u32>, example: u32) -> String {
    match value {
        Some(value) => format!("{key} = {value},"),
        None => format!("-- {key} = {example},"),
    }
}

pub(super) fn window(config: &Config) -> String {
    let window = &config.window;
    let image = match &window.background_image {
        Some(file) => format!("background_image = {},", path(file)),
        None => "-- background_image = \"~/Pictures/wall.png\",".to_owned(),
    };
    format!(
        "-- Окно. decorations: auto, own (своя рамка), system, none.\nreturn {{\n  window = {{\n    \
         decorations = {},\n    tiling = {},\n    opacity = {},\n    blur = {},\n    {image}\n    \
         background_opacity = {},\n    {}\n    {}\n    {}\n  }},\n}}\n",
        quote(window.decorations.name()),
        list(&window.tiling, |name| quote(name)),
        window.opacity,
        window.blur,
        window.background_opacity,
        match &window.background_dir {
            Some(dir) => format!("background_dir = {},", path(dir)),
            None => "-- background_dir = \"~/Pictures/walls\",".to_owned(),
        },
        optional("columns", window.columns, 100),
        optional("rows", window.rows, 30),
    )
}

pub(super) fn effects(config: &Config) -> String {
    let effects = config.effects;
    format!(
        "-- Анимации.\nreturn {{\n  effects = {{\n    cursor_blink = {},\n    \
         cursor_animation = {},\n    cursor_trail = {},\n    smooth_scroll = {},\n  }},\n}}\n",
        effects.cursor_blink, effects.cursor_animation, effects.cursor_trail, effects.smooth_scroll,
    )
}

// умная оболочка: подсказки под командами и реакция на долгие
fn smart_reset(s: &Smart) -> String {
    format!(
        "    reset_on_prompt = {},\n    reset_leave_alternate = {},\n    error_block = {},\n    error_block_width = {},\n",
        s.reset_on_prompt, s.reset_leave_alternate, s.ui.error_block, s.ui.error_block_width
    )
}

fn smart(s: &Smart, scrollbar: bool) -> String {
    let reset = smart_reset(s);
    format!(
        "  scrollbar = {},\n  smart = {{\n    integration = {},\n    startup_fetch = {},\n    fetch_early = {},\n    syntax_highlight = {},\n    color_ls = {},\n    color_nano = {},\n    autosuggest = {},\n    autopair = {},\n    not_found = {},\n    ok = {},\n    empty = {},\n    \
         errors = {},\n{reset}    search_tools = {},\n    long_command = {},\n    glow = {},\n    \
         glow_color = {},\n    notify = {},\n    double_alt_sudo = {},\n  }},\n",
        scrollbar,
        s.integration,
        s.startup_fetch,
        s.fetch_early,
        s.syntax_highlight,
        s.color_ls,
        s.color_nano,
        s.autosuggest,
        s.autopair,
        s.not_found,
        quote(&s.ok),
        quote(&s.empty),
        s.errors,
        list(&s.search_tools, |t| quote(t)),
        s.long_command,
        s.glow,
        quote(&format_color(s.glow_color)),
        s.notify,
        s.double_alt_sudo,
    )
}

fn widgets(config: &Config) -> String {
    let w = config.widgets;
    format!(
        "  -- строка статуса настраивается в statusbar.lua\n  widgets = {{\n    statusbar = {},\n    \
         interval = {},\n    docker = {},\n    \
         -- git status в чужом репозитории может выполнить его код\n    git_changes = {},\n    monitor = {},\n    minimap = {},\n  }},\n",
        w.statusbar, w.interval, w.docker, w.git_changes, w.monitor, w.minimap,
    )
}

// отсортированная таблица переменных или пример в комментарии
fn environment(config: &Config) -> String {
    if config.env.is_empty() {
        return "  -- env = { STARSHIP_CONFIG = \"~/.config/dimaster/starship.toml\" },\n"
            .to_owned();
    }
    let pairs: Vec<_> = config
        .env
        .iter()
        .map(|(k, v)| format!("[{}] = {}", quote(k), quote(v)))
        .collect();
    format!("  env = {{ {} }},\n", pairs.join(", "))
}

fn help_texts(h: &Help) -> String {
    format!(
        "    typo = {},\n    sudo = {},\n    chmod = {},\n    missing = {},\n    similar = {},\n",
        quote(&h.typo),
        quote(&tr(&h.sudo)),
        quote(&tr(&h.chmod)),
        quote(&tr(&h.missing)),
        quote(&tr(&h.similar)),
    )
}

// стандартный список двуязычный, поэтому в файл не пишется
fn denied(h: &Help) -> String {
    match h.denied == Help::default().denied {
        true => "    -- denied = { \"permission denied\" },\n".to_owned(),
        false => format!("    denied = {},\n", list(&h.denied, |t| quote(t))),
    }
}

fn help_lists(h: &Help) -> String {
    let pair = |m: &(String, String)| format!("{{ {}, {} }}", quote(&m.0), quote(&m.1));
    format!(
        "    welcome = {},\n{}    skip = {},\n    managers = {},\n",
        list(&h.welcome, |t| quote(&tr(t))),
        denied(h),
        list(&h.skip, |t| quote(t)),
        list(&h.managers, pair),
    )
}

// приветствие и советы при ошибке
fn help(h: &Help) -> String {
    format!(
        "  help = {{\n    enabled = {},\n    duration = {},\n{}{}  }},\n",
        h.enabled,
        h.duration,
        help_texts(h),
        help_lists(h),
    )
}

fn tuning_numbers(t: &Tuning) -> String {
    format!(
        "    multi_click = {},\n    drag_scroll_step = {},\n    double_alt = {},\n    glow_period = {},\n    bell_flash = {},\n    autosave = {},\n    history_commands = {},\n    history_dirs = {},\n    picker_files = {},\n    picker_depth = {},\n",
        t.multi_click,
        t.drag_scroll_step,
        t.double_alt,
        t.glow_period,
        t.bell_flash,
        t.autosave,
        t.history_commands,
        t.history_dirs,
        t.picker_files,
        t.picker_depth,
    )
}

// клавиша в том виде, в каком её принимает `tuning`
fn chord_text(chord: &Chord) -> String {
    let m = chord.mods;
    let held = [
        (m.ctrl, "ctrl+"),
        (m.shift, "shift+"),
        (m.alt, "alt+"),
        (m.logo, "super+"),
    ];
    let mods: String = held.iter().filter(|h| h.0).map(|h| h.1).collect();
    quote(&format!("{mods}{}", chord.key))
}

fn tuning_extra(t: &Tuning) -> String {
    format!(
        "    suggest_line = {},\n    suggest_word = {},\n    memory_commands = {},\n    memory_lines = {},\n    minimap_margin = {},\n    resize_edge = {},\n    video_width = {},\n    video_fps = {},\n    docker_timeout = {},\n",
        list(&t.suggest_line, chord_text),
        list(&t.suggest_word, chord_text),
        t.memory_commands,
        t.memory_lines,
        t.minimap_margin,
        t.resize_edge,
        t.video_width,
        t.video_fps,
        t.docker_timeout,
    )
}

// тайминги и пределы
fn tuning(t: &Tuning) -> String {
    let pair = |p: &(char, char)| quote(&String::from_iter([p.0, p.1]));
    format!(
        "  tuning = {{\n{}    picker_skip = {},\n    hint_letters = {},\n    pairs = {},\n    \
         presentation_zoom = {},\n    restored_marker = {},\n{}  }},\n",
        tuning_numbers(t),
        list(&t.picker_skip, |s| quote(s)),
        quote(&t.hint_letters),
        list(&t.pairs, pair),
        t.presentation_zoom,
        quote(&tr(&t.restored_marker)),
        tuning_extra(t),
    )
}

// изменённые строки действуют, остальные показывают, что вообще можно менять
fn limit_line(limit: &Limit, chosen: &[(String, u64)]) -> String {
    let found = chosen.iter().find(|c| c.0 == limit.name);
    let (mark, value) = match found {
        Some(c) => ("", c.1),
        None => ("-- ", limit.default),
    };
    format!(
        "    -- {}\n    {mark}{} = {value},\n",
        tr(limit.risk),
        limit.name
    )
}

fn limits(chosen: &[(String, u64)]) -> String {
    let lines: String = ALL.iter().map(|l| limit_line(l, chosen)).collect();
    let title = tr("  -- защитные пределы: раскомментируйте строку, чтобы изменить");
    format!("{title}\n  limits = {{\n{lines}  }},\n")
}

fn dictionary(pairs: &[(String, String)]) -> String {
    list(pairs, |p| format!("[{}] = {}", quote(&p.0), quote(&p.1)))
}

fn own_flags(n: &Native) -> String {
    list(&n.flags, |f| {
        format!("[{}] = {}", quote(&f.0), list(&f.1, |s| quote(s)))
    })
}

fn native_keys(n: &Native) -> String {
    format!(
        "    history_back = {},\n    history_forward = {},\n    complete_keys = {},\n",
        list(&n.history_back, chord_text),
        list(&n.history_forward, chord_text),
        list(&n.complete_keys, chord_text),
    )
}

// удобства shell силами терминала
fn native(n: &Native) -> String {
    format!(
        "  native = {{\n    history_search = {},\n    shell_history = {},\n    complete = {},\n    man_flags = {},\n    fish_flags = {},\n    help_flags = {},\n    flags = {},\n{}    \
         path_commands = {},\n    abbreviations = {},\n    aliases = {},\n    jump = {},\n  }},\n",
        n.history_search,
        n.shell_history,
        n.complete,
        n.man_flags,
        n.fish_flags,
        n.help_flags,
        own_flags(n),
        native_keys(n),
        list(&n.path_commands, |c| quote(c)),
        dictionary(&n.abbreviations),
        dictionary(&n.aliases),
        quote(&n.jump),
    )
}

// клавиши Vi-режима и списков
fn vim_table(vim: &crate::Vim) -> String {
    let keys: String = vim
        .entries()
        .map(|(name, key)| format!("      {name} = {},\n", quote(&key)))
        .collect();
    let press =
        |p: crate::VimPress| quote(&format!("{}{}", if p.ctrl { "ctrl+" } else { "" }, p.ch));
    format!(
        "  vim = {{\n    list_down = {},\n    list_up = {},\n    keys = {{\n{keys}    }},\n  }},\n",
        press(vim.list_down),
        press(vim.list_up),
    )
}

// удобства с клавиатуры: shell и Vi-режим
fn keyboard(config: &Config) -> String {
    native(&config.native)
        + &vim_table(&config.vim)
        + &project(&config.project)
        + &tools(&config.tools)
        + &monitor(&config.monitor)
        + &editing(&config.editing)
        + &files(&config.files)
}

// поиск и дерево папок
fn exploring(f: &crate::Files) -> String {
    format!(
        "    find = {},\n    search = {},\n    tree = {},\n    depth = {},\n    results = {},\n    skip = {},\n    hidden = {},\n    diff_command = {},\n    fallback_width = {},\n    symbols = {},\n",
        quote(&f.find),
        quote(&f.search),
        quote(&f.tree),
        f.depth,
        f.results,
        list(&f.skip, |s| quote(s)),
        f.hidden,
        list(&f.diff_command, |w| quote(w)),
        f.fallback_width,
        list(&f.symbols, |p| format!(
            "[{}] = {}",
            quote(&p.0),
            quote(&p.1)
        )),
    )
}

// команды списка и чтения файлов
fn files(f: &crate::Files) -> String {
    let table = |pairs: &[(String, String)]| {
        list(pairs, |p| format!("[{}] = {}", quote(&p.0), quote(&p.1)))
    };
    format!(
        "  files = {{\n    list = {},\n    show = {},\n    changes = {},\n    examples = {},\n    pages = {},\n    line_numbers = {},\n    show_max_kb = {},\n    icons = {},\n    styles = {},\n    comments = {},\n    keywords = {},\n{}  }},\n",
        quote(&f.list),
        quote(&f.show),
        quote(&f.changes),
        quote(&f.examples),
        list(&f.pages, |p| format!(
            "[{}] = {}",
            quote(&p.0),
            list(&p.1, |l| quote(l))
        )),
        f.line_numbers,
        f.show_max_kb,
        table(&f.icons),
        table(&f.styles),
        table(&f.comments),
        list(&f.keywords, |w| quote(w)),
        exploring(f),
    )
}

// диски, размеры папок и процессы
fn listings(t: &crate::Tools) -> String {
    format!(
        "    disks = {},\n    usage = {},\n    processes = {},\n    rows = {},\n    bar_width = {},\n    skipped_filesystems = {},\n    bar_full = {},\n    bar_empty = {},\n    trash_dir = {},\n",
        quote(&t.disks),
        quote(&t.usage),
        quote(&t.processes),
        t.rows,
        t.bar_width,
        list(&t.skipped_filesystems, |k| quote(k)),
        quote(&t.bar_full),
        quote(&t.bar_empty),
        quote(&t.trash_dir),
    )
}

// правка настроек из палитры команд
fn editing(e: &crate::Editing) -> String {
    let words = |items: &[String]| list(items, |w| quote(w));
    let labels = list(&e.labels, |l| {
        format!("{} = {}", lua_key(&l.0), quote(&l.1))
    });
    let descriptions = list(&e.descriptions, |d| {
        format!("[{}] = {}", quote(&d.0), quote(&d.1))
    });
    format!(
        "  editing = {{\n    editor = {},\n    extensions = {},\n    extra_dirs = {},\n    skip = {},\n    depth = {},\n    binds_file = {},\n    cancel_key = {},\n    clear_key = {},\n    reset_item = {},\n    notice_ms = {},\n    reload_notice = {},\n    backup = {},\n    backups_keep = {},\n    reload_delay_ms = {},\n    ignore = {},\n    labels = {labels},\n    descriptions = {descriptions},\n  }},\n",
        quote(&e.editor),
        words(&e.extensions),
        words(&e.extra_dirs),
        words(&e.skip),
        e.depth,
        quote(&e.binds_file),
        quote(&e.cancel_key),
        quote(&e.clear_key),
        e.reset_item,
        e.notice_ms,
        e.reload_notice,
        e.backup,
        e.backups_keep,
        e.reload_delay_ms,
        words(&e.ignore),
    )
}

fn monitor_tables(m: &crate::Monitor) -> [String; 4] {
    let words = |items: &[String]| list(items, |w| quote(w));
    [
        list(&m.keys, |k| format!("{} = {}", lua_key(&k.0), words(&k.1))),
        list(&m.colors, |c| {
            format!("{} = {}", lua_key(&c.0), quote(&c.1))
        }),
        list(&m.labels, |l| {
            format!("{} = {}", lua_key(&l.0), quote(&l.1))
        }),
        list(&m.sizes, |s| format!("{} = {}", lua_key(&s.0), s.1)),
    ]
}

// монитор процессов
fn monitor(m: &crate::Monitor) -> String {
    let words = |items: &[String]| list(items, |w| quote(w));
    let [keys, colors, labels, sizes] = monitor_tables(m);
    let sorts = words(&m.sorts);
    format!(
        "  monitor = {{\n    command = {},\n    interval_ms = {},\n    panels = {},\n    columns = {},\n    sort = {},\n    tree = {},\n    threads = {},\n    signals = {},\n    confirm = {},\n    cpu_columns = {},\n    bar_full = {},\n    bar_empty = {},\n    branch = {},\n    keys = {keys},\n    colors = {colors},\n    labels = {labels},\n    sizes = {sizes},\n    sorts = {sorts},\n  }},\n",
        quote(&m.command),
        m.interval_ms,
        words(&m.panels),
        words(&m.columns),
        quote(&m.sort),
        m.tree,
        m.threads,
        words(&m.signals),
        m.confirm,
        m.cpu_columns,
        quote(&m.bar_full),
        quote(&m.bar_empty),
        quote(&m.branch),
    )
}

// корзина и архивы
fn tools(t: &crate::Tools) -> String {
    let table = |entries: &[(String, Vec<String>)]| {
        list(entries, |e| {
            format!("[{}] = {}", quote(&e.0), list(&e.1, |w| quote(w)))
        })
    };
    format!(
        "  tools = {{\n    trash = {},\n    unpack = {},\n    pack = {},\n    unpackers = {},\n    packers = {},\n{}  }},\n",
        quote(&t.trash),
        quote(&t.unpack),
        quote(&t.pack),
        table(&t.unpackers),
        table(&t.packers),
        listings(t),
    )
}

// откуда берутся команды проекта
fn project(p: &crate::Project) -> String {
    let files = list(&p.files, |f| {
        format!("[{}] = {}", quote(&f.0), list(&f.1, |c| quote(c)))
    });
    format!(
        "  project = {{\n    just = {},\n    make = {},\n    npm = {},\n    files = {files},\n{}  }},\n",
        p.just,
        p.make,
        quote(&p.npm),
        sources(p),
    )
}

// файлы рецептов и целей
fn sources(p: &crate::Project) -> String {
    format!(
        "    just_files = {},\n    just_run = {},\n    make_files = {},\n    make_run = {},\n    max_kb = {},\n",
        list(&p.just_files, |n| quote(n)),
        quote(&p.just_run),
        list(&p.make_files, |n| quote(n)),
        quote(&p.make_run),
        p.max_kb,
    )
}

// мышь и буфер обмена
fn interaction(config: &Config) -> String {
    format!(
        "  -- выделенное мышью: primary, clipboard или off\n  copy_on_select = {},\n  \
         scroll_multiplier = {},\n  -- программы могут писать в буфер обмена (OSC 52)\n  \
         clipboard_write = {},\n  clipboard_paste_protection = {},\n  \
         mouse_hide_while_typing = {},\n  confirm_close = {},\n",
        quote(config.copy_on_select.name()),
        config.scroll_multiplier,
        config.clipboard_write,
        config.clipboard_paste_protection,
        config.mouse_hide_while_typing,
        config.confirm_close,
    )
}

// что происходит с картинками и макетами при прокрутке и смене ширины
fn wrapping(config: &Config) -> String {
    format!(
        "images_scroll = {},\n  clip_unwrapped = {},",
        config.images_scroll, config.clip_unwrapped,
    )
}

fn renderer_line(config: &Config) -> String {
    let name = if config.cpu_render { "cpu" } else { "gpu" };
    let note = tr("-- cpu экономит память, но без прозрачности; нужен перезапуск");
    format!("{note}\n  renderer = \"{name}\",")
}

#[rustfmt::skip]
pub(super) fn behavior(config: &Config) -> String {
    let shell = match config.shell.is_empty() {
        true => "-- shell = { \"/usr/bin/fish\" }, -- по умолчанию $SHELL".to_owned(),
        false => format!("shell = {},", list(&config.shell, |w| quote(w))),
    };
    format!(
        "-- Поведение терминала.\nreturn {{\n  {}\n  scrollback = {},\n  {shell}\n  {}\n  \
         rtl = {},\n  term = {},\n{}  -- dimaster ctl: управление окнами из командной строки\n  \
         remote_control = {},\n  -- восстановление пишет вывод терминала на диск, поэтому включается явно\n  \
         session = {{ restore = {}, history_lines = {} }},\n}}\n",
        renderer_line(config),
        config.scrollback,
        wrapping(config),
        config.rtl,
        quote(&config.term),
        interaction(config)
            + &smart(&config.smart, config.scrollbar)
            + &help(&config.help)
            + &tuning(&config.tuning)
            + &keyboard(config)
            + &limits(&config.limits)
            + &widgets(config)
            + &environment(config),
        config.remote_control,
        config.restore_session, config.session_history,
    )
}

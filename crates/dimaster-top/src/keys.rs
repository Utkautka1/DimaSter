//! Клавиши из `monitor.keys` и то, что они делают.

use crossterm::event::{KeyCode, KeyEvent};
use dimaster_view::key_name;

use crate::actions;
use crate::app::{App, Mode};
use crate::details;

fn moved(app: &mut App, action: &str) -> bool {
    let page = app.page.max(1) as isize;
    let step = match action {
        "up" => -1,
        "down" => 1,
        "page_up" => -page,
        "page_down" => page,
        "top" => isize::MIN / 2,
        "bottom" => isize::MAX / 2,
        _ => return false,
    };
    let last = app.rows.len().saturating_sub(1) as isize;
    app.selected = (app.selected as isize + step).clamp(0, last.max(0)) as usize;
    true
}

fn details(app: &mut App) {
    let Some(p) = app.current() else {
        return;
    };
    let user = app.users.get(&p.user).cloned();
    let lines = details::lines(
        p,
        &user.unwrap_or_else(|| p.user.to_string()),
        app.config.size("files"),
    );
    app.mode = Mode::Details(lines, 0);
}

fn next_sort(app: &mut App) {
    let sorts = &app.config.sorts;
    let at = sorts.iter().position(|s| *s == app.config.sort);
    let next = at.map_or(0, |i| (i + 1) % sorts.len().max(1));
    if let Some(column) = sorts.get(next) {
        app.config.sort = column.clone();
    }
}

// действия, меняющие вид таблицы; `false` — не о нём
fn view(app: &mut App, action: &str) -> bool {
    match action {
        "pause" => app.flags.paused = !app.flags.paused,
        "tree" => app.config.tree = !app.config.tree,
        "user" => app.flags.own_only = !app.flags.own_only,
        "reverse" => app.flags.reverse = !app.flags.reverse,
        "sort" => next_sort(app),
        "threads" => {
            app.flags.threads = !app.flags.threads;
            app.refresh();
        }
        _ => return false,
    }
    app.arrange();
    true
}

fn open_sort_menu(app: &mut App) {
    let at = app
        .config
        .sorts
        .iter()
        .position(|s| *s == app.config.sort)
        .unwrap_or(0);
    app.mode = Mode::Sort(at);
}

fn act(app: &mut App, action: &str) {
    if view(app, action) {
        return;
    }
    match action {
        "quit" => app.done = true,
        "help" => app.mode = Mode::Help,
        "setup" => app.mode = Mode::Setup(0),
        "search" => app.mode = Mode::Search,
        "filter" => app.mode = Mode::Filter,
        "details" => details(app),
        "signals" => app.mode = Mode::Signals(0),
        "sort_menu" => open_sort_menu(app),
        "tag" => actions::tag(app),
        "untag" => app.tagged.clear(),
        "nice_down" => actions::renice(app, -1),
        "nice_up" => actions::renice(app, 1),
        "kill" => actions::ask(app, libc::SIGTERM),
        "kill_hard" => actions::ask(app, libc::SIGKILL),
        _ => {}
    }
}

fn action_of(app: &App, key: KeyEvent) -> Option<String> {
    let pressed = key_name(key);
    let found = app.config.keys.iter().find(|k| k.1.contains(&pressed));
    found.map(|k| k.0.clone())
}

// стрелки в меню и подробностях те же, что в таблице
fn step(app: &App, key: KeyEvent, at: usize, count: usize) -> Option<usize> {
    let page = app.page.max(1);
    let next = match action_of(app, key)?.as_str() {
        "up" => at.saturating_sub(1),
        "down" => at + 1,
        "page_up" => at.saturating_sub(page),
        "page_down" => at + page,
        "top" => 0,
        "bottom" => count,
        _ => return None,
    };
    Some(next.min(count.saturating_sub(1)))
}

fn signals(app: &mut App, key: KeyEvent, at: usize) {
    if let Some(next) = step(app, key, at, app.config.signals.len()) {
        app.mode = Mode::Signals(next);
        return;
    }
    app.mode = Mode::Table;
    let chosen = app.config.signals.get(at);
    if let Some(signal) = chosen.and_then(|name| actions::number(name))
        && key.code == KeyCode::Enter
    {
        actions::ask(app, signal);
    }
}

fn reading(app: &mut App, key: KeyEvent, lines: Vec<String>, at: usize) {
    let next = step(app, key, at, lines.len());
    app.mode = match next {
        Some(next) => Mode::Details(lines, next),
        None => Mode::Table,
    };
}

fn setup(app: &mut App, key: KeyEvent, at: usize) {
    const COUNT: usize = 5;
    if let Some(next) = step(app, key, at, COUNT) {
        app.mode = Mode::Setup(next);
        return;
    }
    if matches!(key.code, KeyCode::Esc | KeyCode::Char('q')) {
        app.mode = Mode::Table;
        return;
    }
    if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
        toggle_setup(app, at);
    }
    app.mode = Mode::Setup(at);
}

fn toggle_setup(app: &mut App, at: usize) {
    match at {
        0 => app.config.tree = !app.config.tree,
        1 => {
            app.flags.threads = !app.flags.threads;
            app.refresh();
        }
        2 => app.flags.own_only = !app.flags.own_only,
        3 => app.config.confirm = !app.config.confirm,
        4 => app.config.interval_ms = next_interval(app.config.interval_ms),
        _ => {}
    }
    app.arrange();
}

fn next_interval(current: u64) -> u64 {
    match current {
        0..=500 => 1000,
        501..=1000 => 1500,
        1001..=1500 => 2000,
        _ => 500,
    }
}

fn sort_menu(app: &mut App, key: KeyEvent, at: usize) {
    let count = app.config.sorts.len();
    if let Some(next) = step(app, key, at, count) {
        app.mode = Mode::Sort(next);
        return;
    }
    if key.code == KeyCode::Enter
        && let Some(column) = app.config.sorts.get(at)
    {
        if app.config.sort == *column {
            app.flags.reverse = !app.flags.reverse;
        } else {
            app.config.sort = column.clone();
        }
        app.arrange();
    }
    app.mode = Mode::Table;
}

fn typing_in(app: &mut App, key: KeyEvent, is_filter: bool) {
    let target = if is_filter {
        &mut app.filter
    } else {
        &mut app.search
    };
    match key.code {
        KeyCode::Enter => app.mode = Mode::Table,
        KeyCode::Esc => {
            target.clear();
            app.mode = Mode::Table;
        }
        KeyCode::Backspace => drop(target.pop()),
        KeyCode::Char(c) => target.push(c),
        _ => return,
    }
    app.selected = 0;
    app.arrange();
}

fn builtin_fkey(pressed: &str) -> Option<&'static str> {
    match pressed {
        "f2" => Some("setup"),
        "f4" => Some("filter"),
        "f6" => Some("sort_menu"),
        _ => None,
    }
}

fn table(app: &mut App, key: KeyEvent) {
    let pressed = key_name(key);
    // встроенные клавиши F2/F4/F6 работают даже со старым пользовательским config
    if let Some(action) = builtin_fkey(&pressed) {
        return act(app, action);
    }
    if let Some(res) = lua_table_key(app, &pressed) {
        if let Some(msg) = res.strip_prefix("message:") {
            app.message = msg.to_owned();
        } else if !moved(app, &res) {
            act(app, &res);
        }
        return;
    }
    let found = app.config.keys.iter().find(|k| k.1.contains(&pressed));
    let Some(action) = found.map(|k| k.0.clone()) else {
        if key.code == KeyCode::Esc {
            app.search.clear();
            app.arrange();
        }
        return;
    };
    if !moved(app, &action) {
        act(app, &action);
    }
}

fn lua_table_key(app: &App, pressed: &str) -> Option<String> {
    let lua = app.lua.as_ref()?;
    let info = app.current().map(|p| app.proc_info(p));
    lua.on_key(pressed, info.as_ref())
}

impl App {
    pub(crate) fn press(&mut self, key: KeyEvent) {
        self.message.clear();
        match std::mem::take(&mut self.mode) {
            Mode::Search => {
                self.mode = Mode::Search;
                typing_in(self, key, false);
            }
            Mode::Filter => {
                self.mode = Mode::Filter;
                typing_in(self, key, true);
            }
            Mode::Help => {}
            Mode::Setup(at) => setup(self, key, at),
            Mode::Sort(at) => sort_menu(self, key, at),
            Mode::Confirm(signal, targets) => {
                // принимаем y/Y, русскую н/Н и Enter — работает в любой раскладке
                if matches!(
                    key.code,
                    KeyCode::Char('y' | 'Y' | 'н' | 'Н') | KeyCode::Enter
                ) {
                    actions::send(self, signal, &targets);
                }
            }
            Mode::Signals(at) => signals(self, key, at),
            Mode::Details(lines, at) => reading(self, key, lines, at),
            Mode::Table => table(self, key),
        }
    }
}

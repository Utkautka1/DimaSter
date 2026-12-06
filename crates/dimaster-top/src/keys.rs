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

fn act(app: &mut App, action: &str) {
    if view(app, action) {
        return;
    }
    match action {
        "quit" => app.done = true,
        "help" => app.mode = Mode::Help,
        "search" => app.mode = Mode::Search,
        "details" => details(app),
        "signals" => app.mode = Mode::Signals(0),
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

fn typing(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Enter => app.mode = Mode::Table,
        KeyCode::Esc => {
            app.mode = Mode::Table;
            app.search.clear();
        }
        KeyCode::Backspace => drop(app.search.pop()),
        KeyCode::Char(c) => app.search.push(c),
        _ => return,
    }
    app.selected = 0;
    app.arrange();
}

fn table(app: &mut App, key: KeyEvent) {
    let pressed = key_name(key);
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
                typing(self, key);
            }
            Mode::Help => {}
            Mode::Confirm(signal, targets) => {
                if matches!(key.code, KeyCode::Char('y') | KeyCode::Enter) {
                    actions::send(self, signal, &targets);
                }
            }
            Mode::Signals(at) => signals(self, key, at),
            Mode::Details(lines, at) => reading(self, key, lines, at),
            Mode::Table => table(self, key),
        }
    }
}

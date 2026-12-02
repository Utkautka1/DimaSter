//! Клавиши из `monitor.keys` и то, что они делают.

use crossterm::event::{KeyCode, KeyEvent};
use dimaster_i18n::{t, tr};
use dimaster_view::key_name;

use crate::app::{App, Mode};
use crate::process;

const SORTS: [&str; 8] = [
    "cpu", "memory", "time", "pid", "user", "threads", "nice", "command",
];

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

fn ask(app: &mut App, signal: i32) {
    let Some((pid, started)) = app.current().map(|p| (p.pid, p.started)) else {
        return;
    };
    app.mode = Mode::Confirm(signal, pid, started);
    if !app.config.confirm {
        send(app, signal, pid, started);
    }
}

// номер мог достаться другому процессу, пока ждали подтверждения
fn send(app: &mut App, signal: i32, pid: i32, started: u64) {
    app.mode = Mode::Table;
    let same = process::one(pid, 1).is_some_and(|p| p.started == started);
    // SAFETY: kill только отправляет сигнал; номер больше 0 — один процесс
    let sent = same && pid > 0 && unsafe { libc::kill(pid, signal) } == 0;
    let error = match same {
        true => std::io::Error::last_os_error().to_string(),
        false => tr("процесс уже завершён"),
    };
    app.message = match sent {
        true => t!(
            "Сигнал {signal} отправлен: {pid}",
            signal = signal,
            pid = pid
        ),
        false => t!("Сигнал не отправлен: {error}", error = error),
    };
}

fn act(app: &mut App, action: &str) {
    match action {
        "quit" => app.done = true,
        "help" => app.mode = Mode::Help,
        "search" => app.mode = Mode::Search,
        "pause" => app.paused = !app.paused,
        "tree" => app.config.tree = !app.config.tree,
        "user" => app.own_only = !app.own_only,
        "reverse" => app.reverse = !app.reverse,
        "sort" => {
            let at = SORTS.iter().position(|s| *s == app.config.sort);
            app.config.sort = SORTS[at.map_or(0, |i| (i + 1) % SORTS.len())].to_owned();
        }
        "kill" => ask(app, libc::SIGTERM),
        "kill_hard" => ask(app, libc::SIGKILL),
        _ => return,
    }
    app.arrange();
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
    let found = app.config.keys.iter().find(|k| k.1.contains(&pressed));
    let Some(action) = found.map(|k| k.0.clone()) else {
        // Esc снимает поиск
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

impl App {
    pub(crate) fn press(&mut self, key: KeyEvent) {
        self.message.clear();
        match self.mode {
            Mode::Search => typing(self, key),
            Mode::Help => self.mode = Mode::Table,
            Mode::Confirm(signal, pid, started) => match key.code {
                KeyCode::Char('y') | KeyCode::Enter => send(self, signal, pid, started),
                _ => self.mode = Mode::Table,
            },
            Mode::Table => table(self, key),
        }
    }
}

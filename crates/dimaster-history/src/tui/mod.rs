//! Запуск интерактивного TUI-интерфейса истории с безопасным восстановлением терминала.

pub mod keys;
pub mod render;
pub mod state;

use std::io;

use crossterm::event::{self, Event};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode, size,
};

use crate::config::HistoryConfig;
use crate::store::Store;

pub use state::{App, InspectTab, Screen, Selection};

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stderr(), LeaveAlternateScreen);
    }
}

/// Открывает TUI на `stderr` (чтобы `stdout` остался чистым для shell-хука).
pub fn run_tui(
    cfg: &HistoryConfig,
    store: &Store,
    hostname: String,
    session: String,
    cwd: String,
    initial_query: String,
) -> io::Result<Selection> {
    enable_raw_mode()?;
    execute!(io::stderr(), EnterAlternateScreen)?;
    let _guard = TerminalGuard;
    let mut app = App::new(cfg, store, hostname, session, cwd, initial_query);
    let mut out = io::stderr();
    loop {
        let (cols, rows) = size().unwrap_or((80, 24));
        render::draw(&mut out, &app, cols, rows)?;
        if let Event::Key(key) = event::read()? {
            keys::handle_key(&mut app, key);
        }
        if let Some(outcome) = app.outcome.take() {
            return Ok(outcome);
        }
    }
}

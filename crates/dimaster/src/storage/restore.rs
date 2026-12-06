//! Связь открытого окна с хранилищем сессий.

use dimaster_i18n::t;
use dimaster_i18n::tr;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::storage::store::{self, Saved};
use crate::app::view::View;

/// Переменная, по которой новое окно узнаёт свою сессию.
pub(crate) const RESTORE_ENV: &str = "DIMASTER_RESTORE";

/// Сессия для этого окна; для остальных осиротевших открываются новые окна.
pub(crate) fn take_saved(others_running: bool) -> Option<Saved> {
    if let Some(path) = std::env::var_os(RESTORE_ENV) {
        return store::claim(&PathBuf::from(path));
    }
    if others_running {
        return None;
    }
    let orphans = store::orphans(&store::directory()?);
    let (first, rest) = orphans.split_first()?;
    rest.iter()
        .for_each(|path| open_window(None, Some(path.clone())));
    store::claim(first)
}

/// Запускает ещё одно окно в указанном каталоге.
pub(crate) fn open_window(cwd: Option<PathBuf>, restore: Option<PathBuf>) {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).env_remove("DIMASTER_SOCKET");
    if let Some(cwd) = cwd.filter(|d| d.is_dir()) {
        command.current_dir(cwd);
    }
    if let Some(path) = restore {
        command.env(RESTORE_ENV, path);
    }
    match command.spawn() {
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(e) => log::warn!("{}", t!("Не удалось открыть окно: {error}", error = e)),
    }
}

impl View {
    /// Показывает сохранённую историю и запоминает каталог для shell.
    pub(crate) fn restore(&mut self, saved: Saved) {
        if !saved.lines.is_empty() {
            let (lines, marker) = (
                saved.lines.join("\r\n"),
                tr(&self.config.tuning.restored_marker),
            );
            let text = format!("{lines}\r\n\x1b[2m{marker}\x1b[0m\r\n");
            self.term.advance(text.as_bytes());
        }
        self.start_directory = saved.cwd.filter(|d| d.is_dir());
    }

    /// Каталог shell: из OSC 7 или напрямую у процесса.
    pub(crate) fn shell_directory(&self) -> Option<PathBuf> {
        let reported = self.term.cwd().map(PathBuf::from);
        reported.or_else(|| {
            let pid = self.session.as_ref()?.pid();
            std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
        })
    }

    fn snapshot_session(&self) -> Saved {
        let screen = self.term.screen();
        let marker = &self.config.tuning.restored_marker;
        let mut lines: Vec<String> = screen
            .history()
            .map(|r| r.text())
            .chain(screen.rows().iter().map(|r| r.text()))
            .filter(|l| l != marker && *l != tr(marker))
            .collect();
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        let skip = lines.len().saturating_sub(self.config.session_history);
        lines.drain(..skip);
        Saved {
            cwd: self.shell_directory(),
            lines,
        }
    }

    pub(crate) fn save_session(&mut self) {
        self.saved_at = Instant::now();
        // на альтернативном экране (vim, htop) истории shell не видно
        if !self.config.restore_session || self.term.is_alternate() {
            return;
        }
        let Some(directory) = store::directory() else {
            return;
        };
        if let Err(e) = store::save(&directory, &self.snapshot_session()) {
            log::warn!("{}", t!("Сессия не сохранена: {error}", error = e));
        }
    }

    pub(crate) fn autosave(&mut self) {
        if self.saved_at.elapsed() >= Duration::from_secs(self.config.tuning.autosave) {
            self.save_session();
        }
    }

    /// `keep` — окно можно будет восстановить: закрыли последнее.
    pub(crate) fn close_session(&mut self, keep: bool) {
        if keep {
            self.save_session();
        } else if let Some(directory) = store::directory() {
            store::forget(&directory);
        }
    }
}

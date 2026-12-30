//! Действия над процессами: отметка, сигналы и приоритет. Цели — отмеченные,
//! а без отметок выбранный. Номер всегда сверяется с моментом запуска.

use std::io;

use dimaster_i18n::{t, tr};

use crate::app::{App, Mode};
use crate::process;

/// Номер и момент запуска: так новый процесс не примут за прежний.
pub(crate) type Target = (i32, u64);

const SIGNALS: [(&str, i32); 12] = [
    ("HUP", libc::SIGHUP),
    ("INT", libc::SIGINT),
    ("QUIT", libc::SIGQUIT),
    ("ABRT", libc::SIGABRT),
    ("KILL", libc::SIGKILL),
    ("USR1", libc::SIGUSR1),
    ("USR2", libc::SIGUSR2),
    ("PIPE", libc::SIGPIPE),
    ("TERM", libc::SIGTERM),
    ("CONT", libc::SIGCONT),
    ("STOP", libc::SIGSTOP),
    ("TSTP", libc::SIGTSTP),
];

pub(crate) fn number(name: &str) -> Option<i32> {
    SIGNALS.iter().find(|s| s.0 == name).map(|s| s.1)
}

pub(crate) fn targets(app: &App) -> Vec<Target> {
    if !app.tagged.is_empty() {
        let mut found: Vec<Target> = app.tagged.iter().copied().collect();
        found.sort_unstable();
        return found;
    }
    app.current()
        .map(|p| (p.pid, p.started))
        .into_iter()
        .collect()
}

pub(crate) fn tag(app: &mut App) {
    let Some(target) = app.current().map(|p| (p.pid, p.started)) else {
        return;
    };
    if !app.tagged.remove(&target) {
        app.tagged.insert(target);
    }
    app.selected = (app.selected + 1).min(app.rows.len().saturating_sub(1));
}

fn alive((pid, started): Target) -> io::Result<()> {
    match pid > 0 && process::one(pid, 1).is_some_and(|p| p.started == started) {
        true => Ok(()),
        false => Err(io::Error::other(tr("процесс уже завершён"))),
    }
}

fn checked(status: libc::c_int) -> io::Result<()> {
    match status {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

// итог по всем целям: сколько получилось и последняя ошибка
fn each(app: &mut App, targets: &[Target], act: impl Fn(i32) -> io::Result<()>) {
    let mut done = 0;
    let mut failed = None;
    for &target in targets {
        match alive(target).and_then(|()| act(target.0)) {
            Ok(()) => done += 1,
            Err(e) => failed = Some(format!("{}: {e}", target.0)),
        }
    }
    app.message = match failed {
        None => t!("Готово: {count}", count = done),
        Some(error) => t!("Не получилось: {error}", error = error),
    };
}

pub(crate) fn send(app: &mut App, signal: i32, targets: &[Target]) {
    app.mode = Mode::Table;
    // SAFETY: kill только отправляет сигнал; номер проверен и больше нуля
    each(app, targets, |pid| {
        checked(unsafe { libc::kill(pid, signal) })
    });
    app.tagged.clear();
}

pub(crate) fn ask(app: &mut App, signal: i32) {
    let targets = targets(app);
    if targets.is_empty() {
        return;
    }
    match app.config.confirm {
        true => app.mode = Mode::Confirm(signal, targets),
        false => send(app, signal, &targets),
    }
}

/// Меняет nice на `step`: меньше — выше приоритет.
pub(crate) fn renice(app: &mut App, step: i64) {
    let nice: Vec<(i32, i64)> = app.processes.iter().map(|p| (p.pid, p.nice)).collect();
    let targets = targets(app);
    each(app, &targets, |pid| {
        let old = nice.iter().find(|n| n.0 == pid).map_or(0, |n| n.1);
        let new = (old + step).clamp(-20, 19) as libc::c_int;
        let who = pid.unsigned_abs();
        // SAFETY: setpriority только меняет приоритет процесса
        checked(unsafe { libc::setpriority(libc::PRIO_PROCESS, who, new) })
    });
    app.refresh();
}

//! Дополнительные папки из `editing.extra_dirs`: слежение добавляется и
//! снимается вслед за настройками.

use std::path::PathBuf;
use std::sync::Mutex;

use notify::{RecursiveMode, Watcher};

use super::{WATCHER, lock};

static WATCHED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

// `~/` в путях из настроек
fn expand(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(path),
    }
}

pub(super) fn sync(wanted: &[String]) {
    let wanted: Vec<PathBuf> = wanted.iter().map(|p| expand(p)).collect();
    let mut watched = lock(&WATCHED);
    let mut guard = lock(&WATCHER);
    let Some(watcher) = guard.as_mut() else {
        return;
    };
    for old in watched.iter().filter(|p| !wanted.contains(p)) {
        let _ = watcher.unwatch(old);
    }
    let mut active: Vec<PathBuf> = watched
        .iter()
        .filter(|p| wanted.contains(p) && p.is_dir())
        .cloned()
        .collect();
    for new in &wanted {
        if !active.contains(new)
            && new.is_dir()
            && watcher.watch(new, RecursiveMode::Recursive).is_ok()
        {
            active.push(new.clone());
        }
    }
    *watched = active;
}

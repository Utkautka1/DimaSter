//! Слежение за файлами настроек: любой сохранённый файл из каталога настроек
//! и из `editing.extra_dirs` перечитывается сразу, без перезапуска.
//!
//! Правила (пауза, игнорируемые файлы, папки) берутся из `editing` и
//! обновляются при каждом применении настроек — наблюдатель один на процесс.

mod debounce;
mod dirs;
mod rules;

use std::path::Path;
use std::sync::{Arc, Mutex};

use dimaster_config::{Editing, config_dir};
use dimaster_i18n::t;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use rules::Rules;

static RULES: Mutex<Option<Rules>> = Mutex::new(None);
static WATCHER: Mutex<Option<RecommendedWatcher>> = Mutex::new(None);

fn lock<T>(cell: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    cell.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// события чтения вызвали бы бесконечную перезагрузку
fn changed_event(event: &notify::Event) -> bool {
    let kind = matches!(
        event.kind,
        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
    );
    let rules = lock(&RULES);
    kind && rules.as_ref().is_none_or(|r| r.relevant(&event.paths))
}

fn watcher(changed: Arc<dyn Fn() + Send + Sync>) -> notify::Result<RecommendedWatcher> {
    notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok_and(|e| changed_event(&e)) {
            let delay = lock(&RULES).as_ref().map_or(0, |r| r.delay_ms);
            debounce::fire(delay, changed.clone());
        }
    })
}

fn watch_root(root: &Path, changed: Arc<dyn Fn() + Send + Sync>) -> notify::Result<()> {
    std::fs::create_dir_all(root)?;
    let mut watcher = watcher(changed)?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    *lock(&WATCHER) = Some(watcher);
    Ok(())
}

/// Запускает слежение; `changed` вызывается один раз на серию сохранений.
pub(crate) fn start(changed: impl Fn() + Send + Sync + 'static, editing: &Editing) {
    *lock(&RULES) = Some(Rules::new(editing));
    let Some(root) = config_dir() else {
        return;
    };
    if let Err(e) = watch_root(&root, Arc::new(changed)) {
        let message = t!(
            "Перезагрузка конфига на лету недоступна: {error}",
            error = e
        );
        log::warn!("{message}");
        return;
    }
    dirs::sync(&editing.extra_dirs);
}

/// Новые правила из `editing`; папки добавляются и убираются на лету.
pub(crate) fn tune(editing: &Editing) {
    *lock(&RULES) = Some(Rules::new(editing));
    dirs::sync(&editing.extra_dirs);
}

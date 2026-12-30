//! Перепривязка: что записать в файл, когда действию назначают новое
//! сочетание, снимают его или сбрасывают всё.

use std::path::Path;
use std::{fs, io};

use super::chord::Pair;
use super::file::{Entry, read, write};

const NONE: &str = "none";

fn entry((key, mods): &Pair, action: &str) -> Entry {
    Entry {
        key: key.clone(),
        mods: mods.clone(),
        action: action.to_owned(),
    }
}

/// Записи после смены: у действия остаётся только новое сочетание, прежние
/// (`old` — то, что действует сейчас) снимаются. Новое вытесняет и чужое
/// действие на той же клавише.
pub(crate) fn changed(
    before: Vec<Entry>,
    action: &str,
    old: &[Pair],
    new: Option<&Pair>,
) -> Vec<Entry> {
    let same_chord = |e: &Entry| new.is_some_and(|n| (&e.key, &e.mods) == (&n.0, &n.1));
    let mut kept: Vec<Entry> = before
        .into_iter()
        .filter(|e| e.action != action && !same_chord(e))
        .collect();
    for pair in old.iter().filter(|p| Some(*p) != new) {
        let removed = entry(pair, NONE);
        if !kept.contains(&removed) {
            kept.push(removed);
        }
    }
    kept.extend(new.map(|pair| entry(pair, action)));
    kept
}

/// `new` — `None` снимает сочетание.
pub(crate) fn rebind(
    path: &Path,
    keep: usize,
    action: &str,
    old: &[Pair],
    new: Option<&Pair>,
) -> io::Result<()> {
    save_copy(path, keep)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    write(path, &changed(read(path), action, old, new))
}

// прежний файл остаётся в `backups/edits/`: руками его могли править иначе
fn save_copy(path: &Path, keep: usize) -> io::Result<()> {
    let custom_dir = dimaster_config::config_dir().filter(|root| path.starts_with(root));
    match custom_dir.as_deref().or_else(|| path.parent()) {
        Some(root) => crate::storage::backup::save(root, path, keep).map(drop),
        None => Ok(()),
    }
}

/// Все свои клавиши отменяются: остаются клавиши по умолчанию.
pub(crate) fn reset(path: &Path, keep: usize) -> io::Result<()> {
    save_copy(path, keep)?;
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(key: &str, mods: &str) -> Pair {
        (key.to_owned(), mods.to_owned())
    }

    #[test]
    fn moves_an_action_and_frees_the_old_key() {
        let old = [pair("c", "ctrl+shift")];
        let new = pair("y", "ctrl+shift");
        let first = changed(Vec::new(), "copy", &old, Some(&new));
        assert_eq!(first.len(), 2);
        assert_eq!(first[0].action, NONE);
        // второй перенос не плодит записей про прежнее сочетание
        let again = changed(
            first,
            "copy",
            std::slice::from_ref(&new),
            Some(&pair("t", "alt")),
        );
        let actions: Vec<&str> = again.iter().map(|e| e.action.as_str()).collect();
        assert_eq!(actions.iter().filter(|a| **a == "copy").count(), 1);
    }

    #[test]
    fn rewriting_keeps_a_copy_of_the_hand_edited_file() {
        let root = std::env::temp_dir().join(format!("dimaster-assign-{}", std::process::id()));
        fs::create_dir_all(&root).expect("папка");
        let file = root.join("binds.lua");
        fs::write(
            &file,
            "return { keys = { { key = \"x\", action = \"none\" } } }",
        )
        .expect("файл");
        rebind(&file, 3, "copy", &[], Some(&pair("y", "ctrl"))).expect("запись");
        let saved = fs::read_dir(root.join("backups/edits"))
            .expect("копии")
            .count();
        assert_eq!(saved, 1);
        reset(&file, 0).expect("сброс");
        assert!(!file.exists());
        fs::remove_dir_all(root).expect("уборка");
    }

    #[test]
    fn a_taken_key_goes_to_the_new_action() {
        let before = changed(Vec::new(), "paste", &[], Some(&pair("y", "ctrl")));
        let after = changed(before, "copy", &[], Some(&pair("y", "ctrl")));
        assert!(after.iter().all(|e| e.action != "paste"));
    }
}

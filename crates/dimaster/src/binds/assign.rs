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
    action: &str,
    old: &[Pair],
    new: Option<&Pair>,
) -> io::Result<()> {
    write(path, &changed(read(path), action, old, new))
}

/// Все свои клавиши отменяются: остаются клавиши по умолчанию.
pub(crate) fn reset(path: &Path) -> io::Result<()> {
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
    fn a_taken_key_goes_to_the_new_action() {
        let before = changed(Vec::new(), "paste", &[], Some(&pair("y", "ctrl")));
        let after = changed(before, "copy", &[], Some(&pair("y", "ctrl")));
        assert!(after.iter().all(|e| e.action != "paste"));
    }
}

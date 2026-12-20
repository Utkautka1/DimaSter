//! Что предложить по `Tab`: команды, флаги и файлы.
//!
//! Если предложить нечего, возвращается `None` и дополняет сам shell.

mod words;

use std::path::{Path, PathBuf};

use crate::app::view::View;
use crate::modes::picker::shell_escape;

/// Дополняемое слово и чем его можно заменить.
pub(crate) struct Found {
    pub(crate) word: String,
    pub(crate) items: Vec<String>,
}

/// Стирает набранное слово и вставляет выбранное; после каталога без пробела.
pub(crate) fn replace(word: &str, choice: &str) -> Vec<u8> {
    let mut bytes = vec![0x7f; word.chars().count()];
    bytes.extend_from_slice(choice.as_bytes());
    if !choice.trim_end_matches('\'').ends_with('/') {
        bytes.push(b' ');
    }
    bytes
}

// `~/` и относительные пути считаются от дома и каталога shell
fn resolve(directory: &str, cwd: &Path) -> PathBuf {
    match (directory.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => cwd.join(directory),
    }
}

// каталог как набран и как он называется, плюс начало имени
fn parts(word: &str) -> Option<(&str, String, String)> {
    let split = word.rfind('/').map_or(0, |i| i + 1);
    let (directory, start) = word.split_at(split);
    let value = |text| {
        Some(
            words::split(text)?
                .pop()
                .map_or_else(String::new, |w| w.value),
        )
    };
    Some((directory, value(directory)?, value(start)?))
}

// набранная часть пути остаётся как есть, экранируется только имя
fn files(word: &str, cwd: &Path, only_directories: bool, limit: usize) -> Vec<String> {
    let Some((typed, directory, start)) = parts(word) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(resolve(&directory, cwd)) else {
        return Vec::new();
    };
    let scan_cap = limit.saturating_mul(20).max(1000);
    let mut found: Vec<String> = entries
        .flatten()
        .take(scan_cap)
        .filter_map(|e| {
            let is_directory = e.path().is_dir();
            let name = e.file_name().into_string().ok()?;
            let hidden = name.starts_with('.') && !start.starts_with('.');
            let fits = name.starts_with(&start) && !name.chars().any(char::is_control);
            (fits && !hidden && (is_directory || !only_directories)).then(|| {
                let slash = if is_directory { "/" } else { "" };
                format!("{typed}{}{slash}", shell_escape(&name))
            })
        })
        .collect();
    found.sort();
    found.truncate(limit);
    found
}

fn arguments(view: &mut View, typed: &[&str], word: &str) -> Vec<String> {
    let program = typed.first().copied().unwrap_or_default();
    if word.starts_with('-') {
        let native = view.config.native.clone();
        // Внешние fish/man/--help могут идти долго — отпускаем блокировку терминала.
        view.term.release();
        let found = crate::assist::flags::find(&native, typed, word);
        view.term.acquire();
        return found;
    }
    let listed = view
        .config
        .native
        .path_commands
        .iter()
        .any(|c| c == program);
    if !(listed || word.contains('/')) {
        return Vec::new();
    }
    let cwd = view.shell_directory().unwrap_or_else(|| ".".into());
    files(word, &cwd, program == "cd", view.config.tuning.picker_files)
}

/// Варианты для набранной строки.
pub(crate) fn find(view: &mut View, input: &str, spaced: bool) -> Option<Found> {
    // незакрытые кавычки разбирает только сам shell
    let parsed = words::split(input)?;
    let word = match spaced {
        true => "",
        false => parsed.last()?.raw,
    };
    if parsed.is_empty() {
        return None;
    }
    let first = !spaced && parsed.len() == 1 && !word.contains('/');
    let items = match first {
        true => view.syntax.names(word),
        false => {
            let mut typed: Vec<&str> = parsed.iter().map(|w| w.value.as_str()).collect();
            // дополняемое слово само не подкоманда
            if !spaced {
                typed.pop();
            }
            arguments(view, &typed, word)
        }
    };
    // единственный вариант, равный набранному, — решать shell
    let useless = items.is_empty() || items == [word];
    (!useless).then(|| Found {
        word: word.to_owned(),
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_files_and_keeps_the_typed_directory() {
        let root = std::env::temp_dir().join(format!("dimaster-tab-{}", std::process::id()));
        std::fs::create_dir_all(root.join("sub/my dir")).expect("каталог");
        std::fs::write(root.join("sub/my.txt"), "").expect("файл");
        assert_eq!(
            files("sub/my", &root, false, 10),
            ["sub/'my dir'/", "sub/my.txt"]
        );
        assert_eq!(files("sub/my", &root, true, 10), ["sub/'my dir'/"]);
        assert_eq!(
            files("sub/'my dir'/", &root, false, 10),
            Vec::<String>::new()
        );
        std::fs::create_dir_all(root.join("sub/my dir/папка")).expect("каталог");
        assert_eq!(
            files("sub/'my dir'/", &root, true, 10),
            ["sub/'my dir'/папка/"]
        );
        assert_eq!(replace("my", "my.txt"), b"\x7f\x7fmy.txt ");
        assert_eq!(replace("", "'a b'/"), b"'a b'/");
        std::fs::remove_dir_all(root).expect("уборка");
    }
}

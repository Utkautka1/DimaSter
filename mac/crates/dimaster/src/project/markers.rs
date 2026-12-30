//! Файлы-признаки из `project.files`: наличие файла (или файла по шаблону
//! `*.c`) добавляет его команды. `{file}` и `{stem}` подставляются по каждому
//! найденному файлу, `{name}` — имя папки проекта.

use std::path::Path;

use super::source::{Source, plain};

// сколько файлов по шаблону получают свои команды
const PER_PATTERN: usize = 6;

// имена в корне папки под шаблон с одной `*`; без `*` — сам файл или папка
fn matching(directory: &Path, pattern: &str) -> Vec<String> {
    let Some((head, tail)) = pattern.split_once('*') else {
        let present = directory.join(pattern).exists();
        return if present {
            vec![pattern.to_owned()]
        } else {
            Vec::new()
        };
    };
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let names = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned());
    let mut found: Vec<String> = names
        .filter(|n| n.len() > head.len() + tail.len() && n.starts_with(head) && n.ends_with(tail))
        .collect();
    found.sort();
    found
}

// имя папки годится для образа и пакета: строчные буквы, цифры, `-`
fn project_name(directory: &Path) -> String {
    let raw = directory
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let name: String = raw
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let name = name.trim_matches('-').to_owned();
    if name.is_empty() {
        "app".to_owned()
    } else {
        name
    }
}

fn stem(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(head, _)| head)
}

// `None`, если имя файла не годится для командной строки
fn fill(command: &str, file: Option<&str>, name: &str) -> Option<String> {
    let text = command.replace("{name}", name);
    let Some(file) = file else {
        return Some(text);
    };
    plain(file).then(|| text.replace("{file}", file).replace("{stem}", stem(file)))
}

fn per_file(command: &str) -> bool {
    command.contains("{file}") || command.contains("{stem}")
}

/// Команды по таблице `files`: имя или шаблон → шаблоны команд; `limit` — сколько
/// файлов по шаблону получают свои команды.
pub(super) fn expand(
    source: &Source,
    table: &[(String, Vec<String>)],
    limit: usize,
) -> Vec<String> {
    let name = project_name(source.directory);
    let mut found = Vec::new();
    for (pattern, templates) in table {
        let files = matching(source.directory, pattern);
        for command in templates.iter().filter(|_| !files.is_empty()) {
            let count = if per_file(command) { limit } else { 1 };
            let each = files.iter().take(count);
            found.extend(each.filter_map(|f| fill(command, Some(f), &name)));
        }
    }
    found
}

pub(super) fn commands(source: &Source) -> Vec<String> {
    expand(source, &source.project.files, PER_PATTERN)
}

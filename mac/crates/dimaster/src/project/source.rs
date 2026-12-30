//! Чтение файлов проекта: размер ограничен, формат разбирается здесь, а не
//! в каждом разборщике.

use std::path::Path;

use dimaster_config::Project;
use serde_json::Value;

pub(super) struct Source<'a> {
    pub(super) directory: &'a Path,
    pub(super) project: &'a Project,
}

// имя уходит в строку shell, поэтому только безопасные знаки
pub(super) fn plain(name: &str) -> bool {
    let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.' | '/');
    !name.is_empty() && !name.starts_with(['-', '.', '_']) && name.chars().all(safe)
}

// комментарии `//` и `/* */` вне строк: так пишут deno.jsonc и tsconfig
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut chars, mut quoted) = (text.chars().peekable(), false);
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('"', _) => {
                quoted = !quoted;
                out.push(c);
            }
            ('\\', Some(_)) if quoted => {
                out.push(c);
                out.extend(chars.next());
            }
            ('/', Some('/')) if !quoted => drop(chars.by_ref().find(|&n| n == '\n')),
            ('/', Some('*')) if !quoted => skip_block(&mut chars),
            _ => out.push(c),
        }
    }
    out
}

fn skip_block(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    let mut last = ' ';
    for c in chars.by_ref() {
        if (last, c) == ('*', '/') {
            return;
        }
        last = c;
    }
}

impl Source<'_> {
    pub(super) fn exists(&self, name: &str) -> bool {
        self.directory.join(name).exists()
    }

    /// Текст файла, если он обычный и не больше `max_kb`.
    pub(super) fn read(&self, name: &str) -> Option<String> {
        let path = self.directory.join(name);
        let limit = self.project.max_kb.saturating_mul(1024);
        let small = std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= limit);
        small.then(|| std::fs::read_to_string(path).ok()).flatten()
    }

    /// Первый существующий файл из списка и его текст.
    pub(super) fn first(&self, names: &[&str]) -> Option<String> {
        names.iter().find_map(|n| self.read(n))
    }

    pub(super) fn json(&self, name: &str) -> Option<Value> {
        let text = self.read(name)?;
        serde_json::from_str(&strip_comments(&text)).ok()
    }

    pub(super) fn toml(&self, name: &str) -> Option<toml::Value> {
        toml::from_str(&self.read(name)?).ok()
    }

    pub(super) fn yaml(&self, names: &[&str]) -> Option<serde_yaml_ng::Value> {
        serde_yaml_ng::from_str(&self.first(names)?).ok()
    }
}

/// Имена, годные для командной строки.
pub(super) fn keys<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    names.filter(|n| plain(n)).map(str::to_owned).collect()
}

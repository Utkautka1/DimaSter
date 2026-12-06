//! Файл с клавишами: простой Lua, который пишет программа и читает человек.

use std::path::Path;
use std::{fs, io};

use regex::Regex;

const HEADER: &str = "-- Свои клавиши: этот файл пишет меню «Изменение биндов» в палитре команд.\n\
-- Его можно править руками; действие \"none\" снимает сочетание.\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) key: String,
    pub(crate) mods: String,
    pub(crate) action: String,
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn unescape(text: &str) -> String {
    text.replace("\\\"", "\"").replace("\\\\", "\\")
}

fn pattern() -> Regex {
    let part = r#""((?:[^"\\]|\\.)*)""#;
    let line = format!(r"key = {part}, mods = {part}, action = {part}");
    Regex::new(&line).expect("шаблон записи клавиши")
}

pub(crate) fn parse(text: &str) -> Vec<Entry> {
    let re = pattern();
    let found = re.captures_iter(text);
    found
        .map(|c| Entry {
            key: unescape(&c[1]),
            mods: unescape(&c[2]),
            action: unescape(&c[3]),
        })
        .collect()
}

pub(crate) fn read(path: &Path) -> Vec<Entry> {
    parse(&fs::read_to_string(path).unwrap_or_default())
}

fn line(entry: &Entry) -> String {
    format!(
        "    {{ key = \"{}\", mods = \"{}\", action = \"{}\" }},\n",
        escape(&entry.key),
        escape(&entry.mods),
        escape(&entry.action)
    )
}

/// Снятые сочетания идут первыми: новое на ту же клавишу их перекроет.
pub(crate) fn render(entries: &[Entry]) -> String {
    let mut sorted = entries.to_vec();
    sorted.sort_by_key(|e| e.action != "none");
    let body: String = sorted.iter().map(line).collect();
    format!("{HEADER}return {{\n  keys = {{\n{body}  }},\n}}\n")
}

pub(crate) fn write(path: &Path, entries: &[Entry]) -> io::Result<()> {
    fs::write(path, render(entries))
}

/// Таблица из файла как выражение Lua; `None`, если файла нет или он пуст.
pub(crate) fn literal(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let start = text
        .split_inclusive('\n')
        .scan(0, |at, l| {
            let here = *at;
            *at += l.len();
            Some((here, l))
        })
        .find(|(_, l)| l.trim_start().starts_with("return"))?;
    let rest = text[start.0..].trim_start().strip_prefix("return")?;
    Some(rest.trim().to_owned()).filter(|r| !r.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_back_with_odd_keys() {
        let entries = vec![
            Entry {
                key: "\"".into(),
                mods: "ctrl".into(),
                action: "copy".into(),
            },
            Entry {
                key: "c".into(),
                mods: "ctrl+shift".into(),
                action: "none".into(),
            },
        ];
        let text = render(&entries);
        let back = parse(&text);
        assert_eq!(back[0].action, "none");
        assert_eq!(back[1].key, "\"");
        assert!(text.contains("return {"));
    }
}

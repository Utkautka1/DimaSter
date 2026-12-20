//! `justfile` и `Makefile`: рецепты и цели в начале строки.

use super::source::{Source, plain};

// первая нетривиальная часть до `:`; `None` — не цель и не рецепт
fn head(line: &str) -> Option<&str> {
    if line.starts_with(char::is_whitespace) || line.starts_with(['#', '[']) {
        return None;
    }
    let (head, rest) = line.split_once(':')?;
    // `x := 1`, `x ::= 1` и `x = a:b` — присваивания
    (!rest.starts_with(['=', ':']) && !head.contains('=')).then_some(head)
}

/// Цели Makefile: `a b: deps` даёт `a` и `b`; шаблоны и `.PHONY` пропускаются.
pub(super) fn make_targets(text: &str) -> Vec<String> {
    let lines = text.lines().filter_map(head);
    let words = lines.flat_map(|h| h.split_whitespace());
    let names = words.map(|w| w.trim_start_matches('@'));
    names.filter(|n| plain(n)).map(str::to_owned).collect()
}

// рецепт just: `имя параметры:`; параметры могут быть со значением по умолчанию
fn recipe(line: &str) -> Option<&str> {
    let words = ["set ", "alias ", "import ", "mod ", "export ", "unexport "];
    if words.iter().any(|w| line.starts_with(w)) {
        return None;
    }
    let colon = line.find(':')?;
    let assignment = line[colon..].starts_with(":=");
    let name = line[..colon].split_whitespace().next()?;
    (!assignment && !line.starts_with(char::is_whitespace)).then_some(name.trim_start_matches('@'))
}

/// Рецепты justfile; закрытые (`_имя`, `[private]`) не показываются.
pub(super) fn just_recipes(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut private = false;
    for line in text.lines() {
        if line.trim() == "[private]" {
            private = true;
        } else if line.starts_with('[') || line.starts_with('#') {
            continue;
        } else if let Some(name) = recipe(line).filter(|n| plain(n)) {
            if !private {
                found.push(name.to_owned());
            }
            private = false;
        }
    }
    found
}

pub(super) fn just(source: &Source) -> Vec<String> {
    let project = source.project;
    let files: Vec<&str> = project.just_files.iter().map(String::as_str).collect();
    let text = source.first(&files).filter(|_| project.just);
    let names = text.map(|t| just_recipes(&t)).unwrap_or_default();
    names
        .iter()
        .map(|n| format!("{} {n}", project.just_run))
        .collect()
}

pub(super) fn make(source: &Source) -> Vec<String> {
    let project = source.project;
    let files: Vec<&str> = project.make_files.iter().map(String::as_str).collect();
    let text = source.first(&files).filter(|_| project.make);
    let names = text.map(|t| make_targets(&t)).unwrap_or_default();
    names
        .iter()
        .map(|n| format!("{} {n}", project.make_run))
        .collect()
}

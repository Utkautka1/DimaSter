//! `dimaster examples`: короткие примеры команд (замена `tldr` и `navi`) без
//! сети. Свои страницы из `files.pages` заменяют встроенные.

use std::io::{self, IsTerminal, Write};

use dimaster_config::Files;
use dimaster_i18n::{tr, trf};

use crate::commands::pretty::{Paint, clean};

// команда, пример и описание; перевод описаний — в общей таблице языка
const BUILT_IN: &str = include_str!("../../../../assets/examples.tsv");

/// Страницы «имя → строки»: свои первыми и вместо одноимённых встроенных.
fn pages(files: &Files) -> Vec<(String, Vec<String>)> {
    let mut found = files.pages.clone();
    let own = found.len();
    for row in BUILT_IN.lines() {
        let mut fields = row.split('\t');
        let (Some(name), Some(example), Some(about)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if found[..own].iter().any(|p| p.0 == name) {
            continue;
        }
        let line = format!("{example}  # {}", tr(about));
        match found.iter_mut().find(|p| p.0 == name) {
            Some(page) => page.1.push(line),
            None => found.push((name.to_owned(), vec![line])),
        }
    }
    found
}

/// Страница по имени, а если её нет — все строки со словом.
fn find(pages: &[(String, Vec<String>)], query: &str) -> Vec<String> {
    if let Some(page) = pages.iter().find(|p| p.0 == query) {
        return page.1.clone();
    }
    let wanted = query.to_lowercase();
    let lines = pages.iter().flat_map(|p| &p.1);
    let matching = lines.filter(|l| l.to_lowercase().contains(&wanted));
    matching.cloned().collect()
}

// пример обычным цветом, пояснение приглушено
fn paint_line(paint: Paint<'_>, line: &str) -> String {
    let line = clean(line);
    match line.split_once("  # ") {
        Some((example, about)) => format!("  {example}  {}", paint.apply("comment", about)),
        None => format!("  {line}"),
    }
}

fn names(pages: &[(String, Vec<String>)]) -> Vec<String> {
    let mut names: Vec<&str> = pages.iter().map(|p| p.0.as_str()).collect();
    names.sort_unstable();
    vec![clean(&names.join("  "))]
}

pub(crate) fn run(files: &Files, args: &[String]) -> io::Result<()> {
    let pages = pages(files);
    let query = args.join(" ");
    let lines = match query.is_empty() {
        true => names(&pages),
        false => find(&pages, &query),
    };
    if lines.is_empty() {
        let message = trf("примеров нет: {name}", &[("name", &query)]);
        return Err(io::Error::other(message));
    }
    let colored = io::stdout().is_terminal();
    let paint = Paint { files, colored };
    let mut out = io::stdout().lock();
    lines
        .iter()
        .try_for_each(|l| writeln!(out, "{}", paint_line(paint, l)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_pages_replace_built_in_and_search_works() {
        let files = Files {
            pages: vec![("tar".into(), vec!["tar --help".into()])],
            ..Files::default()
        };
        let pages = pages(&files);
        assert_eq!(find(&pages, "tar"), ["tar --help"]);
        assert!(find(&pages, "git").len() > 3);
        assert!(find(&pages, "ss -ltnp")[0].starts_with("ss -ltnp  # "));
        assert!(find(&pages, "нет такого").is_empty());
        assert!(BUILT_IN.lines().all(|l| l.split('\t').count() == 3));
    }
}

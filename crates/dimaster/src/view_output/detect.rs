//! Что за данные в тексте: JSON, строки JSON или таблица.

use regex::Regex;
use serde_json::Value;

/// Расширение файла для `dimaster view` и его содержимое.
pub(crate) type Found = (&'static str, String);

fn json(text: &str) -> Option<Found> {
    let trimmed = text.trim();
    if trimmed.starts_with(['{', '[']) && serde_json::from_str::<Value>(trimmed).is_ok() {
        return Some(("json", trimmed.to_owned()));
    }
    // по одному JSON в строке (логи, `docker inspect --format`) — это массив
    let lines: Vec<&str> = trimmed.lines().filter(|l| !l.trim().is_empty()).collect();
    let all = lines.len() > 1
        && lines
            .iter()
            .all(|l| serde_json::from_str::<Value>(l).is_ok());
    all.then(|| ("json", format!("[{}]", lines.join(","))))
}

// столбцы по разделителю: одинаковое число у большинства строк
fn rows_by(lines: &[&str], split: impl Fn(&str) -> Vec<String>) -> Option<Vec<Vec<String>>> {
    let rows: Vec<Vec<String>> = lines.iter().map(|l| split(l)).collect();
    let width = rows.first()?.len();
    let same = rows.iter().filter(|r| r.len() == width).count();
    (width >= 2 && same * 10 >= rows.len() * 8).then_some(rows)
}

fn delimited(lines: &[&str], delimiter: char) -> Option<Vec<Vec<String>>> {
    rows_by(lines, |l| l.split(delimiter).map(str::to_owned).collect())
}

fn aligned(lines: &[&str], gap: usize) -> Option<Vec<Vec<String>>> {
    let re = Regex::new(&format!(" {{{gap},}}")).ok()?;
    rows_by(lines, |l| re.split(l.trim()).map(str::to_owned).collect())
}

fn tsv(rows: &[Vec<String>]) -> String {
    rows.iter()
        .map(|r| r.join("\t"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Таблица любого вида приводится к TSV или CSV.
fn table(text: &str, gap: usize) -> Option<Found> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() < 2 {
        return None;
    }
    if delimited(&lines, '\t').is_some() {
        return Some(("tsv", lines.join("\n")));
    }
    if delimited(&lines, ',').is_some() {
        return Some(("csv", lines.join("\n")));
    }
    aligned(&lines, gap).map(|rows| ("tsv", tsv(&rows)))
}

pub(crate) fn detect(text: &str, gap: usize) -> Option<Found> {
    json(text).or_else(|| table(text, gap))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_json_lines_and_tables() {
        assert_eq!(detect("{\"a\": 1}", 2).expect("json").0, "json");
        let lines = detect("{\"a\":1}\n{\"a\":2}\n", 2).expect("jsonl");
        assert_eq!(lines, ("json", "[{\"a\":1},{\"a\":2}]".to_owned()));
        assert_eq!(detect("a\tb\n1\t2", 2).expect("tsv").0, "tsv");
        assert_eq!(detect("a,b\n1,2\n3,4", 2).expect("csv").0, "csv");
        let aligned = detect("NAME  STATUS\nweb   up\ndb    down", 2).expect("aligned");
        assert_eq!(
            aligned,
            ("tsv", "NAME\tSTATUS\nweb\tup\ndb\tdown".to_owned())
        );
    }

    #[test]
    fn ordinary_text_is_not_a_table() {
        assert_eq!(detect("привет мир", 2), None);
        assert_eq!(detect("one line, with commas", 2), None);
        assert_eq!(detect("a b\nc d e\nf", 2), None);
    }
}

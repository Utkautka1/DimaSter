//! Простая подсветка построчно: комментарии, строки, числа и ключевые слова.

use super::{Paint, lookup};

// длина строки в кавычках вместе с ними; незакрытая тянется до конца
fn quoted(rest: &str) -> usize {
    let mut chars = rest.char_indices();
    let Some((_, quote)) = chars.next() else {
        return 0;
    };
    let mut escaped = false;
    for (at, c) in chars {
        if c == quote && !escaped {
            return at + c.len_utf8();
        }
        escaped = c == '\\' && !escaped;
    }
    rest.len()
}

fn word_length(rest: &str) -> usize {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    rest.find(|c| !part(c)).unwrap_or(rest.len())
}

// стиль и длина следующего куска строки
fn token(paint: Paint<'_>, rest: &str, comment: Option<&str>) -> (&'static str, usize) {
    let first = rest.chars().next().unwrap_or(' ');
    if comment.is_some_and(|c| rest.starts_with(c)) {
        return ("comment", rest.len());
    }
    // одиночный апостроф в Rust — время жизни, а не строка
    let closed = first == '\'' && rest[1..].contains('\'');
    if matches!(first, '"' | '`') || closed {
        return ("string", quoted(rest));
    }
    let length = word_length(rest);
    if length == 0 {
        return ("", first.len_utf8());
    }
    let word = &rest[..length];
    let style = match word {
        w if w.starts_with(|c: char| c.is_ascii_digit()) => "number",
        w if paint.files.keywords.iter().any(|k| k == w) => "keyword",
        _ => "",
    };
    (style, length)
}

pub(super) fn line(paint: Paint<'_>, text: &str, extension: &str) -> String {
    let comment = lookup(&paint.files.comments, extension);
    // неизвестный формат остаётся без раскраски
    if comment.is_none() && extension != "json" {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (style, length) = token(paint, rest, comment);
        let (head, tail) = rest.split_at(length);
        out.push_str(&paint.apply(style, head));
        rest = tail;
    }
    out
}

#[cfg(test)]
mod tests {
    use dimaster_config::Files;

    use super::*;

    #[test]
    fn colors_keywords_strings_and_comments() {
        let files = Files::default();
        let paint = Paint {
            files: &files,
            colored: true,
        };
        let shown = line(paint, "let a = \"x // y\"; // z", "rs");
        assert!(shown.starts_with("\x1b[35mlet\x1b[0m a"));
        assert!(shown.contains("\x1b[32m\"x // y\"\x1b[0m"));
        assert!(shown.ends_with("\x1b[2m// z\x1b[0m"));
        assert_eq!(line(paint, "let x", "txt"), "let x");
        assert!(line(paint, "fn f<'a>() {}", "rs").contains("\x1b[35mfn"));
    }
}

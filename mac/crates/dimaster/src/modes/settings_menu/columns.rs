//! Две выровненные колонки для списков меню настроек.

use unicode_width::UnicodeWidthStr;

// слишком широкая первая колонка съела бы всё место второй
const MAX_FIRST: usize = 34;
// пояснение длиннее обрезается с многоточием, а не краем панели
const MAX_SECOND: usize = 58;

fn cut(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        if out.width() + 1 >= width {
            break;
        }
        out.push(ch);
    }
    out + "…"
}

/// `имя  пояснение` с общей шириной первой колонки.
pub(crate) fn aligned(rows: &[(String, String)]) -> Vec<String> {
    let first = rows.iter().map(|r| r.0.width()).max().unwrap_or(0);
    let first = first.min(MAX_FIRST);
    let line = |(left, right): &(String, String)| {
        let left = cut(left, first);
        let pad = " ".repeat(first.saturating_sub(left.width()));
        format!("{left}{pad}   {}", cut(right, MAX_SECOND))
            .trim_end()
            .to_owned()
    };
    rows.iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_the_first_column() {
        let rows = vec![("ab".into(), "x".into()), ("abcd".into(), "y".into())];
        assert_eq!(aligned(&rows), ["ab     x", "abcd   y"]);
        assert_eq!(cut("абвгдеж", 4), "абв…");
    }
}

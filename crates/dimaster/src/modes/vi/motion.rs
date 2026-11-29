//! Поиск позиций внутри строки: слова и символы.

// пробел, буквы с цифрами и знаки — три вида, из которых состоят слова
fn class(c: char, big: bool) -> u8 {
    match c {
        c if c.is_whitespace() => 0,
        c if big || c.is_alphanumeric() || c == '_' => 1,
        _ => 2,
    }
}

fn starts(text: &[char], at: usize, big: bool) -> bool {
    let kind = class(text[at], big);
    kind != 0 && (at == 0 || class(text[at - 1], big) != kind)
}

fn ends(text: &[char], at: usize, big: bool) -> bool {
    let kind = class(text[at], big);
    kind != 0 && text.get(at + 1).is_none_or(|&c| class(c, big) != kind)
}

/// Начало следующего слова; `from = None` — с начала строки.
pub(super) fn next_word(text: &[char], from: Option<usize>, big: bool) -> Option<usize> {
    let start = from.map_or(0, |f| f + 1);
    (start..text.len()).find(|&i| starts(text, i, big))
}

/// Начало слова левее `from`; `from = None` — с конца строки.
pub(super) fn previous_word(text: &[char], from: Option<usize>, big: bool) -> Option<usize> {
    let end = from.map_or(text.len(), |f| f.min(text.len()));
    (0..end).rev().find(|&i| starts(text, i, big))
}

pub(super) fn word_end(text: &[char], from: Option<usize>, big: bool) -> Option<usize> {
    let start = from.map_or(0, |f| f + 1);
    (start..text.len()).find(|&i| ends(text, i, big))
}

/// `f`, `F`, `t`, `T`: колонка символа или соседней с ним.
pub(super) fn find(
    text: &[char],
    from: usize,
    wanted: char,
    (back, till): (bool, bool),
) -> Option<usize> {
    // при повторе `t` не должен застревать перед уже найденным символом
    let skip = usize::from(till) + 1;
    let found = match back {
        true => (0..(from + 1).saturating_sub(skip).min(text.len()))
            .rev()
            .find(|&i| text[i] == wanted),
        false => (from + skip..text.len()).find(|&i| text[i] == wanted),
    }?;
    Some(match (till, back) {
        (false, _) => found,
        (true, false) => found - 1,
        (true, true) => found + 1,
    })
}

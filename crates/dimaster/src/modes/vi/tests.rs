use dimaster_grid::{Size, search_pattern};

use super::*;

fn setup() -> (Terminal, Vi) {
    let mut term = Terminal::new(Size { rows: 5, cols: 30 });
    term.advance(b"one two.x three\r\n  four\r\n\r\ntwo");
    (term, Vi::new(Point { line: 0, col: 0 }))
}

fn keys(vi: &mut Vi, term: &Terminal, text: &str) -> Option<Outcome> {
    let vim = Vim::default();
    text.chars()
        .map(|c| vi.press(Press::Char(c), &vim, 0, term))
        .last()
}

fn at(vi: &Vi) -> (u64, usize) {
    (vi.cursor.line, vi.cursor.col)
}

#[test]
fn words_counts_and_columns() {
    let (term, mut vi) = setup();
    for (typed, expected) in [
        ("ww", (0, 7)),
        ("0W", (0, 4)),
        ("E", (0, 8)),
        ("02e", (0, 6)),
        ("$b", (0, 10)),
        ("j^", (1, 2)),
        ("k0", (0, 0)),
        ("3j", (3, 0)),
        ("{", (2, 0)),
        ("gG", (4, 0)),
    ] {
        keys(&mut vi, &term, typed);
        assert_eq!(at(&vi), expected, "{typed}");
    }
}

#[test]
fn character_search_and_repeat() {
    let (term, mut vi) = setup();
    keys(&mut vi, &term, "fo");
    assert_eq!(at(&vi), (0, 6));
    keys(&mut vi, &term, "0te");
    assert_eq!(at(&vi), (0, 1));
    keys(&mut vi, &term, ";");
    assert_eq!(at(&vi), (0, 12));
    keys(&mut vi, &term, "$Fo,");
    assert_eq!(vi.cursor.col, 6);
}

#[test]
fn yank_word_line_and_matches() {
    let (term, mut vi) = setup();
    assert_eq!(keys(&mut vi, &term, "yw"), Some(Outcome::Yank));
    assert_eq!(term.selected_text(vi.selection().unwrap()), "one");
    let (term, mut vi) = setup();
    assert_eq!(keys(&mut vi, &term, "2yy"), Some(Outcome::Yank));
    assert_eq!(
        term.selected_text(vi.selection().unwrap()),
        "one two.x three\n  four"
    );
    let (term, mut vi) = setup();
    let matches = term.search(&search_pattern("two", false).unwrap());
    vi.jump(&matches, true);
    assert_eq!(at(&vi), (0, 4));
    vi.jump(&matches, false);
    assert_eq!(at(&vi), (3, 0));
}

#[test]
fn rebound_keys_and_escape() {
    let (term, mut vi) = setup();
    let vim = Vim::default();
    keys(&mut vi, &term, "v");
    assert_eq!(vi.press(Press::Escape, &vim, 0, &term), Outcome::Stay);
    assert_eq!(vi.press(Press::Escape, &vim, 0, &term), Outcome::Exit);
}

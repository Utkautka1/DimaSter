use super::*;

fn snapshot(rows: &[&str], cursor: (usize, usize)) -> Snapshot {
    Snapshot {
        title: "DimaSter".into(),
        label: "Терминал".into(),
        rows: rows.iter().map(|r| (*r).to_owned()).collect(),
        cursor,
    }
}

fn node(update: &TreeUpdate, id: NodeId) -> &Node {
    &update.nodes.iter().find(|(i, _)| *i == id).unwrap().1
}

#[test]
fn window_holds_terminal_with_one_run_per_row() {
    let update = tree(&snapshot(&["$ ls", "файл"], (0, 0)));
    assert_eq!(update.tree.as_ref().unwrap().root, WINDOW);
    assert_eq!(update.focus, TERMINAL);
    assert_eq!(node(&update, WINDOW).role(), Role::Window);
    assert_eq!(node(&update, TERMINAL).role(), Role::Terminal);
    assert_eq!(node(&update, TERMINAL).children(), [row_id(0), row_id(1)]);
}

#[test]
fn rows_carry_text_and_utf8_lengths() {
    let update = tree(&snapshot(&["aй世"], (0, 0)));
    let run = node(&update, row_id(0));
    assert_eq!(run.role(), Role::TextRun);
    assert_eq!(run.value(), Some("aй世"));
    assert_eq!(run.character_lengths(), [1, 2, 3]);
}

#[test]
fn caret_is_reported_in_characters_not_cells() {
    // иероглиф занимает две ячейки, но это один знак
    assert_eq!(char_at_cell("世界x", 0), 0);
    assert_eq!(char_at_cell("世界x", 1), 0);
    assert_eq!(char_at_cell("世界x", 2), 1);
    assert_eq!(char_at_cell("世界x", 4), 2);
}

#[test]
fn caret_after_the_end_of_a_short_row() {
    assert_eq!(char_at_cell("ab", 40), 2);
    let update = tree(&snapshot(&["ab"], (0, 40)));
    let selection = node(&update, TERMINAL).text_selection().unwrap();
    assert_eq!(selection.focus.character_index, 2);
    assert_eq!(selection.anchor, selection.focus);
}

#[test]
fn caret_on_a_row_selects_that_row() {
    let update = tree(&snapshot(&["one", "two"], (1, 1)));
    let selection = node(&update, TERMINAL).text_selection().unwrap();
    assert_eq!(selection.focus.node, row_id(1));
    assert_eq!(selection.focus.character_index, 1);
}

#[test]
fn empty_screen_still_has_a_valid_tree() {
    let update = tree(&snapshot(&[], (0, 0)));
    assert_eq!(update.nodes.len(), 2);
    assert!(node(&update, TERMINAL).text_selection().is_none());
}

#[test]
fn window_and_terminal_are_named() {
    let update = tree(&snapshot(&["x"], (0, 0)));
    assert_eq!(node(&update, WINDOW).label(), Some("DimaSter"));
    assert_eq!(node(&update, TERMINAL).label(), Some("Терминал"));
}

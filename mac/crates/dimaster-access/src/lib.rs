//! Дерево доступности терминала для экранных дикторов (AT-SPI, UIA, NSAccessibility).
//!
//! Окно рисуется на видеокарте, поэтому системе нечего прочитать: без этого
//! дерева диктор видит пустой прямоугольник. Здесь по снимку экрана строится
//! дерево «окно → терминал → строки текста» с положением курсора. Модуль не
//! зависит от окна и проверяется тестами; подключает его само приложение.

use accesskit::{Node, NodeId, Role, TextPosition, TextSelection, TreeId, TreeInfo, TreeUpdate};
use unicode_width::UnicodeWidthChar;

/// Всё, что диктору нужно знать об экране в данный момент.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    /// Заголовок окна.
    pub title: String,
    /// Название самого терминала, как его произнесёт диктор.
    pub label: String,
    /// Видимые строки сверху вниз.
    pub rows: Vec<String>,
    /// Курсор: строка и колонка в ячейках (широкий знак занимает две).
    pub cursor: (usize, usize),
}

const WINDOW: NodeId = NodeId(0);
const TERMINAL: NodeId = NodeId(1);
// строки получают номера после окна и терминала
const FIRST_ROW: u64 = 2;

fn row_id(index: usize) -> NodeId {
    NodeId(FIRST_ROW + index as u64)
}

/// Номер знака, на котором стоит курсор в колонке `cell`.
///
/// Колонки считаются ячейками, а диктор — знаками: для широких иероглифов и
/// комбинируемых символов они расходятся. За концом строки курсор встаёт после
/// последнего знака.
pub fn char_at_cell(text: &str, cell: usize) -> usize {
    let mut used = 0;
    for (index, ch) in text.chars().enumerate() {
        used += ch.width().unwrap_or(0);
        if used > cell {
            return index;
        }
    }
    text.chars().count()
}

/// Длина каждого знака в байтах: так AccessKit находит границы знаков в UTF-8.
fn character_lengths(text: &str) -> Vec<u8> {
    text.chars().map(|c| c.len_utf8() as u8).collect()
}

fn text_run(text: &str) -> Node {
    let mut node = Node::new(Role::TextRun);
    node.set_value(text);
    node.set_character_lengths(character_lengths(text));
    node
}

fn caret(snapshot: &Snapshot) -> Option<TextSelection> {
    let (row, cell) = snapshot.cursor;
    let text = snapshot.rows.get(row)?;
    let position = TextPosition {
        node: row_id(row),
        character_index: char_at_cell(text, cell),
    };
    Some(TextSelection {
        anchor: position,
        focus: position,
    })
}

fn terminal(snapshot: &Snapshot) -> Node {
    let mut node = Node::new(Role::Terminal);
    node.set_label(snapshot.label.as_str());
    node.set_children((0..snapshot.rows.len()).map(row_id).collect::<Vec<_>>());
    if let Some(selection) = caret(snapshot) {
        node.set_text_selection(selection);
    }
    node
}

fn window(snapshot: &Snapshot) -> Node {
    let mut node = Node::new(Role::Window);
    node.set_label(snapshot.title.as_str());
    node.set_children([TERMINAL]);
    node
}

/// Полное дерево: адаптер сам находит отличия от прошлого.
pub fn tree(snapshot: &Snapshot) -> TreeUpdate {
    let mut nodes = vec![(WINDOW, window(snapshot)), (TERMINAL, terminal(snapshot))];
    for (index, text) in snapshot.rows.iter().enumerate() {
        nodes.push((row_id(index), text_run(text)));
    }
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(WINDOW)),
        tree_id: TreeId::ROOT,
        // фокус всегда в терминале: другого элемента в окне нет
        focus: TERMINAL,
    }
}

#[cfg(test)]
mod tests;

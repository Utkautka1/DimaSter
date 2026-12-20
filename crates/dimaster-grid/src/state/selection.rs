//! Выделение текста.
//!
//! Строки адресуются постоянными номерами (с учётом вытесненных из истории),
//! поэтому выделение не «уезжает», когда программа продолжает печатать.

use std::borrow::Cow;

use crate::{Cell, Flags, Placement, PromptMark, Row, Terminal};

/// Клетка в постоянных координатах.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Point {
    /// Постоянный номер строки с учётом вытесненной истории.
    pub line: u64,
    /// Индекс колонки в строке (с 0).
    pub col: usize,
}

/// Режим выделения текста.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionKind {
    /// По символам.
    Simple,
    /// По границам слов.
    Word,
    /// Целыми строками.
    Line,
    /// Прямоугольный блок.
    Block,
}

/// Выделение от точки нажатия до текущей.
#[derive(Debug, Clone, Copy)]
pub struct Selection {
    /// Способ расширения выделения.
    pub kind: SelectionKind,
    /// Начальная точка выделения (где нажата кнопка).
    pub anchor: Point,
    /// Текущая точка выделения (куда перемещён указатель).
    pub head: Point,
}

/// Выделение, приведённое к упорядоченным границам (обе включительно).
#[derive(Debug, Clone, Copy)]
pub struct Span {
    start: Point,
    end: Point,
    block: bool,
}

impl Span {
    /// Проверяет, попадает ли клетка `(line, col)` внутрь выделения.
    pub fn contains(&self, line: u64, col: usize) -> bool {
        if self.block {
            let (left, right) = (self.start.col, self.end.col);
            return (self.start.line..=self.end.line).contains(&line)
                && (left..=right).contains(&col);
        }
        (self.start..=self.end).contains(&Point { line, col })
    }

    // диапазон колонок, выделенных в строке
    fn columns(&self, line: u64) -> (usize, usize) {
        let first = if self.block || line == self.start.line {
            self.start.col
        } else {
            0
        };
        let last = if self.block || line == self.end.line {
            self.end.col
        } else {
            usize::MAX
        };
        (first, last)
    }
}

// символы, из которых состоят слова, пути и адреса
fn is_word(ch: char, word_chars: &str) -> bool {
    ch.is_alphanumeric() || word_chars.contains(ch)
}

impl Terminal {
    /// Постоянный номер верхней видимой строки при прокрутке на `scroll`.
    pub fn visible_line(&self, scroll: usize) -> u64 {
        let screen = self.screen();
        screen.evicted + screen.history.len().saturating_sub(scroll) as u64
    }

    /// Возвращает строку по её постоянному номеру (из истории или видимого экрана).
    pub fn line(&self, line: u64) -> Option<Cow<'_, Row>> {
        let screen = self.screen();
        let index = usize::try_from(line.checked_sub(screen.evicted)?).ok()?;
        match screen.history.get(index) {
            Some(row) => Some(Cow::Borrowed(row)),
            None => screen
                .rows
                .get(index - screen.history.len())
                .map(Cow::Borrowed),
        }
    }

    pub(crate) fn line_mark(&self, line: u64) -> Option<PromptMark> {
        let screen = self.screen();
        let index = usize::try_from(line.checked_sub(screen.evicted)?).ok()?;
        match screen.history.get(index) {
            Some(row) => row.mark,
            None => screen.rows.get(index - screen.history.len())?.mark,
        }
    }

    /// Картинки строки без распаковки истории: рендер опрашивает их каждый кадр.
    pub fn line_images(&self, line: u64) -> &[Placement] {
        let screen = self.screen();
        let index = line.checked_sub(screen.evicted);
        let Some(index) = index.and_then(|i| usize::try_from(i).ok()) else {
            return &[];
        };
        match screen.history.get(index) {
            Some(row) => &row.images,
            None => screen
                .rows
                .get(index - screen.history.len())
                .map_or(&[], |row| &row.images),
        }
    }

    /// Расширяет выделение до слов или строк и упорядочивает концы.
    pub fn span(&self, selection: Selection) -> Span {
        let Selection { kind, anchor, head } = selection;
        let (mut start, mut end) = (anchor.min(head), anchor.max(head));
        match kind {
            SelectionKind::Simple => {}
            SelectionKind::Word => {
                start.col = self.word_edge(start, false);
                end.col = self.word_edge(end, true);
            }
            SelectionKind::Line => (start.col, end.col) = (0, usize::MAX),
            SelectionKind::Block => {
                (start.col, end.col) = (anchor.col.min(head.col), anchor.col.max(head.col));
            }
        }
        Span {
            start,
            end,
            block: kind == SelectionKind::Block,
        }
    }

    fn word_edge(&self, from: Point, forward: bool) -> usize {
        let Some(row) = self.line(from.line) else {
            return from.col;
        };
        let word_chars = self.state.word_chars.as_str();
        let mut col = from.col;
        if !is_word_cell(&row.cells, col, word_chars) {
            return col;
        }
        while let Some(next) = if forward {
            col.checked_add(1)
        } else {
            col.checked_sub(1)
        } && is_word_cell(&row.cells, next, word_chars)
        {
            col = next;
        }
        col
    }

    /// Текст выделения; мягкие переносы не превращаются в переводы строк.
    pub fn selected_text(&self, selection: Selection) -> String {
        let span = self.span(selection);
        let range = self.line_range();
        if range.is_empty() {
            return String::new();
        }
        let first_line = span.start.line.max(range.start);
        let last_line = span.end.line.min(range.end - 1);
        let mut out = String::new();
        for line in first_line..=last_line {
            let Some(row) = self.line(line) else { continue };
            let (first, last) = span.columns(line);
            let text = row.slice_text(first, last);
            let joined = row.wrapped && !span.block;
            out.push_str(if joined { &text } else { text.trim_end() });
            if !joined && line != span.end.line {
                out.push('\n');
            }
        }
        out
    }
}

fn is_word_cell(cells: &[Cell], col: usize, word_chars: &str) -> bool {
    let Some(cell) = cells.get(col) else {
        return false;
    };
    if cell.style.flags.contains(Flags::WIDE_TAIL) {
        return col
            .checked_sub(1)
            .and_then(|c| cells.get(c))
            .is_some_and(|c| is_word(c.ch, word_chars));
    }
    is_word(cell.ch, word_chars)
}

//! Строка сетки вместе с метаданными переноса и shell-интеграции.

use crate::{Cell, Flags, Placement};

/// Метки OSC 133: по ним будет работать переход между командами.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptMark {
    /// Начало приглашения командной оболочки.
    Prompt,
    /// Начало вывода команды.
    Output,
    /// Приглашение команды, завершившейся с ошибкой.
    Failed,
}

/// Строка экрана или истории.
#[derive(Debug, Clone)]
pub struct Row {
    /// Ячейки строки.
    pub cells: Vec<Cell>,
    /// Редкие комбинируемые знаки (колонка, строка UTF-8); пусто в 99.9% строк.
    pub extras: Vec<(u16, String)>,
    /// Строка продолжается на следующей (мягкий перенос).
    pub wrapped: bool,
    /// Метка интеграции с shell (OSC 133), если присутствует.
    pub mark: Option<PromptMark>,
    /// Картинки, начинающиеся на этой строке.
    pub images: Vec<Placement>,
    /// `Some` — строка выведена без автопереноса: при сужении окна она не
    /// переламывается, а не поместившиеся клетки ждут здесь расширения.
    pub clip: Option<Vec<Cell>>,
    /// Есть ли в строке широкие символы (позволяет пропускать split_wide на ASCII).
    pub(crate) has_wide: bool,
}

impl Row {
    /// Создаёт строку указанной ширины, заполненную копиями `fill`.
    pub fn new(cols: usize, fill: &Cell) -> Self {
        Self {
            cells: vec![*fill; cols],
            extras: Vec::new(),
            wrapped: false,
            mark: None,
            images: Vec::new(),
            clip: None,
            has_wide: fill.style.flags.contains(Flags::WIDE),
        }
    }

    // заглушка без выделения памяти на время обмена буферами
    pub(crate) fn empty() -> Self {
        Self {
            cells: Vec::new(),
            extras: Vec::new(),
            wrapped: false,
            mark: None,
            images: Vec::new(),
            clip: None,
            has_wide: false,
        }
    }

    pub(crate) fn reset(&mut self, cols: usize, fill: &Cell) {
        if self.cells.len() == cols {
            self.cells.fill(*fill);
        } else {
            self.cells.clear();
            self.cells.resize(cols, *fill);
        }
        self.extras.clear();
        self.wrapped = false;
        self.mark = None;
        self.images.clear();
        self.clip = None;
        self.has_wide = fill.style.flags.contains(Flags::WIDE);
    }

    /// Комбинируемые знаки колонки `col`, если они есть.
    pub fn extra(&self, col: usize) -> Option<&str> {
        if self.extras.is_empty() {
            return None;
        }
        let target = u16::try_from(col).ok()?;
        self.extras
            .iter()
            .find(|(c, _)| *c == target)
            .map(|(_, s)| s.as_str())
    }

    /// Добавляет комбинируемый знак к колонке `col` с защитой от «zalgo»-потока.
    pub(crate) fn push_extra(&mut self, col: usize, mark: char) {
        let Ok(target) = u16::try_from(col) else {
            return;
        };
        if let Some((_, s)) = self.extras.iter_mut().find(|(c, _)| *c == target) {
            if s.len() < 32 {
                s.push(mark);
            }
        } else {
            let mut s = String::with_capacity(4);
            s.push(mark);
            self.extras.push((target, s));
        }
    }

    /// Удаляет комбинируемые знаки в диапазоне колонок `start..end`.
    #[inline]
    pub(crate) fn clear_extras(&mut self, start: usize, end: usize) {
        if self.extras.is_empty() {
            return;
        }
        self.extras
            .retain(|(c, _)| usize::from(*c) < start || usize::from(*c) >= end);
    }

    pub(crate) fn is_blank(&self) -> bool {
        !self.wrapped
            && self.images.is_empty()
            && self.extras.is_empty()
            && self.cells.iter().all(|c| *c == Cell::default())
    }

    pub(crate) fn starts_wide(&self) -> bool {
        self.cells
            .first()
            .is_some_and(|c| c.style.flags.contains(Flags::WIDE))
    }

    /// Текст строки без хвостовых пробелов и вторых половин широких символов.
    pub fn text(&self) -> String {
        let mut out = self.slice_text(0, usize::MAX);
        out.truncate(out.trim_end().len());
        out
    }

    /// Текст колонок `first..=last` как есть.
    pub(crate) fn slice_text(&self, first: usize, last: usize) -> String {
        let count = last.saturating_sub(first).saturating_add(1);
        let mut out = String::new();
        for (offset, cell) in self.cells.iter().skip(first).take(count).enumerate() {
            if cell.style.flags.contains(Flags::WIDE_TAIL) {
                continue;
            }
            out.push(cell.ch);
            if let Some(extra) = self.extra(first + offset) {
                out.push_str(extra);
            }
        }
        out
    }

    pub(crate) fn resize(&mut self, cols: usize) {
        self.cells.resize(cols, Cell::default());
        self.extras.retain(|(c, _)| usize::from(*c) < cols);
    }
}

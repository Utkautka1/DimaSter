//! Операции, меняющие содержимое и положение курсора.

use crate::terminal::State;
use crate::{Cell, Flags, Row};

impl State {
    pub(crate) fn blank(&self) -> Cell {
        Cell::blank(self.cursor.style)
    }

    pub(crate) fn line_feed(&mut self) {
        self.cursor.pending_wrap = false;
        if self.cursor.row == self.screen.bottom {
            // курсор вне боковых полей область не прокручивает
            if self.within_margins() {
                let fill = self.blank();
                self.screen.scroll_up(1, &fill);
            }
        } else if self.cursor.row + 1 < self.screen.rows.len() {
            self.cursor.row += 1;
        }
    }

    pub(crate) fn reverse_line_feed(&mut self) {
        self.cursor.pending_wrap = false;
        if self.cursor.row == self.screen.top {
            if self.within_margins() {
                let fill = self.blank();
                self.screen.scroll_down(1, &fill);
            }
        } else {
            self.cursor.row = self.cursor.row.saturating_sub(1);
        }
    }

    /// Абсолютное перемещение; в origin mode отсчёт идёт от полей.
    pub(crate) fn goto(&mut self, row: usize, col: usize) {
        let screen = &self.screen;
        let (base, last, left, right) = match self.modes.origin {
            true => (screen.top, screen.bottom, screen.left, screen.right),
            false => (0, screen.rows.len() - 1, 0, screen.cols() - 1),
        };
        self.cursor.row = (base + row).min(last);
        self.set_col((left + col).min(right));
    }

    pub(crate) fn set_row(&mut self, row: usize) {
        let (base, last) = match self.modes.origin {
            true => (self.screen.top, self.screen.bottom),
            false => (0, self.screen.rows.len() - 1),
        };
        self.cursor.row = (base + row).min(last);
        self.cursor.pending_wrap = false;
    }

    pub(crate) fn set_col(&mut self, col: usize) {
        self.cursor.col = col.min(self.screen.cols() - 1);
        self.cursor.pending_wrap = false;
    }

    /// Относительный сдвиг по вертикали, не выходящий за область прокрутки.
    pub(crate) fn move_vertical(&mut self, delta: isize) {
        let row = self.cursor.row;
        let top = if row >= self.screen.top {
            self.screen.top
        } else {
            0
        };
        let last = self.screen.rows.len() - 1;
        let bottom = if row <= self.screen.bottom {
            self.screen.bottom
        } else {
            last
        };
        self.cursor.row = row.saturating_add_signed(delta).clamp(top, bottom);
        self.cursor.pending_wrap = false;
    }

    pub(crate) fn tab(&mut self, count: usize, forward: bool) {
        let (left, right) = (self.left_edge(), self.right_edge());
        let mut col = self.cursor.col;
        for _ in 0..count.min(self.tabs.len()) {
            col = if forward {
                (col + 1..right).find(|&c| self.tabs[c]).unwrap_or(right)
            } else {
                (left..col).rev().find(|&c| self.tabs[c]).unwrap_or(left)
            };
        }
        self.set_col(col);
    }

    // Затирая половину широкого символа, нужно убрать и вторую
    pub(crate) fn split_wide(&mut self, row: usize, start: usize, end: usize) {
        let cells = &mut self.screen.rows[row].cells;
        for edge in [start, end] {
            if edge > 0 && edge < cells.len() && cells[edge].style.flags.contains(Flags::WIDE_TAIL)
            {
                cells[edge - 1] = Cell::blank(cells[edge - 1].style);
                cells[edge] = Cell::blank(cells[edge].style);
            }
        }
    }

    pub(crate) fn erase_cells(&mut self, start: usize, end: usize) {
        let row = self.cursor.row;
        let end = end.min(self.screen.cols());
        self.split_wide(row, start, end);
        self.overwrite_images(row, start..end);
        let fill = self.blank();
        self.screen.rows[row].cells[start..end].fill(fill);
        self.screen.rows[row]
            .images
            .retain(|p| !(start..end).contains(&p.col));
        if end == self.screen.cols() {
            self.screen.rows[row].wrapped = false;
            // стёртый до конца хвост не должен вернуться при расширении
            if let Some(tail) = &mut self.screen.rows[row].clip {
                tail.clear();
            }
        }
        self.cursor.pending_wrap = false;
    }

    fn erase_rows(&mut self, range: std::ops::Range<usize>) {
        let cols = self.screen.cols();
        range
            .clone()
            .for_each(|row| self.overwrite_images(row, 0..cols));
        let blank = Row::new(cols, &self.blank());
        self.screen.rows[range].fill(blank);
    }

    /// EL: 0 — до конца строки, 1 — от начала, 2 — всю.
    pub(crate) fn erase_line(&mut self, mode: u16) {
        let (col, cols) = (self.cursor.col, self.screen.cols());
        match mode {
            0 => self.erase_cells(col, cols),
            1 => self.erase_cells(0, col + 1),
            2 => self.erase_cells(0, cols),
            _ => {}
        }
    }

    /// ED: как EL для всего экрана, 3 — очистка истории.
    pub(crate) fn erase_display(&mut self, mode: u16) {
        let (row, count) = (self.cursor.row, self.screen.rows.len());
        match mode {
            0 => {
                self.erase_line(0);
                self.erase_rows(row + 1..count);
            }
            1 => {
                self.erase_line(1);
                self.erase_rows(0..row);
            }
            2 => {
                self.erase_rows(0..count);
                self.remove_overhanging_images();
            }
            3 => self.screen.history.clear(),
            _ => {}
        }
    }

    // конец строки для сдвига символов: правое поле или край экрана
    fn shift_end(&self) -> Option<usize> {
        match self.screen.narrowed() {
            false => Some(self.screen.cols()),
            true => self.within_margins().then(|| self.screen.right + 1),
        }
    }

    pub(crate) fn insert_blank(&mut self, count: usize) {
        let (row, col) = (self.cursor.row, self.cursor.col);
        let Some(end) = self.shift_end() else { return };
        let count = count.min(end - col);
        let fill = self.blank();
        self.split_wide(row, col, end - count);
        self.split_wide(row, end, end);
        let target = &mut self.screen.rows[row];
        shift_row_images(&mut target.images, col, end, count as isize);
        let cells = &mut target.cells[col..end];
        cells.rotate_right(count);
        cells[..count].fill(fill);
    }

    pub(crate) fn delete_chars(&mut self, count: usize) {
        let (row, col) = (self.cursor.row, self.cursor.col);
        let Some(end) = self.shift_end() else { return };
        let count = count.min(end - col);
        let fill = self.blank();
        self.split_wide(row, col, col + count);
        self.split_wide(row, end, end);
        let target = &mut self.screen.rows[row];
        shift_row_images(&mut target.images, col, end, -(count as isize));
        let cells = &mut target.cells[col..end];
        cells.rotate_left(count);
        let tail = cells.len() - count;
        cells[tail..].fill(fill);
        self.cursor.pending_wrap = false;
    }

    /// IL/DL: вставка и удаление строк действуют только внутри полей.
    pub(crate) fn shift_lines(&mut self, count: usize, insert: bool) {
        let rows = self.screen.top..=self.screen.bottom;
        if !rows.contains(&self.cursor.row) || !self.within_margins() {
            return;
        }
        let top = std::mem::replace(&mut self.screen.top, self.cursor.row);
        let fill = self.blank();
        if insert {
            self.screen.scroll_down(count, &fill);
        } else {
            self.delete_lines(count, &fill);
        }
        self.screen.top = top;
        self.set_col(self.screen.left);
    }

    // удалённые строки не должны попадать в историю, даже если top == 0
    fn delete_lines(&mut self, count: usize, fill: &Cell) {
        if self.screen.narrowed() {
            return self.screen.scroll_span(count, true, fill);
        }
        let (top, bottom) = (self.screen.top, self.screen.bottom);
        let count = count.min(bottom - top + 1);
        self.screen.rows[top..=bottom].rotate_left(count);
        let blank = Row::new(self.screen.cols(), fill);
        self.screen.rows[bottom + 1 - count..=bottom].fill(blank);
    }

    pub(crate) fn set_scroll_region(&mut self, top: usize, bottom: usize) {
        let bottom = bottom.min(self.screen.rows.len() - 1);
        if top < bottom {
            self.screen.top = top;
            self.screen.bottom = bottom;
            self.goto(0, 0);
        }
    }

    pub(crate) fn save_cursor(&mut self) {
        self.saved[usize::from(self.alternate)] = self.cursor;
    }

    pub(crate) fn restore_cursor(&mut self) {
        self.cursor = self.saved[usize::from(self.alternate)];
        self.cursor.row = self.cursor.row.min(self.screen.rows.len() - 1);
        self.cursor.col = self.cursor.col.min(self.screen.cols() - 1);
    }

    /// Переключает основной и альтернативный экраны (nvim, htop, less).
    pub(crate) fn set_alternate(&mut self, on: bool) {
        if self.alternate == on {
            return;
        }
        std::mem::swap(&mut self.screen, &mut self.other);
        self.alternate = on;
        if on {
            self.screen.top = 0;
            self.screen.bottom = self.screen.rows.len() - 1;
            self.screen.reset_margins();
            self.entered_full_screen();
            let count = self.screen.rows.len();
            self.erase_rows(0..count);
        } else {
            // При выходе освобождаем картинки, ссылки и extra с альтернативного экрана.
            let blank = Row::new(self.other.cols(), &Cell::default());
            self.other.rows.fill(blank);
        }
    }
}

fn shift_row_images(images: &mut Vec<crate::Placement>, col: usize, end: usize, delta: isize) {
    if delta >= 0 {
        let shift = delta as usize;
        images.retain_mut(|p| {
            if (col..end).contains(&p.col) {
                p.col += shift;
                p.col < end
            } else {
                true
            }
        });
    } else {
        let shift = (-delta) as usize;
        images.retain_mut(|p| {
            if (col..col + shift).contains(&p.col) {
                false
            } else {
                if (col + shift..end).contains(&p.col) {
                    p.col -= shift;
                }
                true
            }
        });
    }
}

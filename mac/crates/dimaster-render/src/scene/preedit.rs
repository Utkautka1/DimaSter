//! Набор IME: ещё не отправленный текст поверх строки курсора.

use dimaster_font::Metrics;
use dimaster_grid::{Flags, Row, Size, Terminal};

use crate::scene::frame::{Builder, Quad};
use crate::text::runs::Run;

// раскладывает набранное по клеткам теми же правилами ширины, что и терминал
fn layout(text: &str, cols: usize) -> (Row, usize) {
    // Запас ширины не даёт однострочному терминалу прокрутить начало длинного текста.
    let wide = cols.max(text.chars().count() * 2).clamp(2, 4096);
    let mut grid = Terminal::new(Size {
        rows: 1,
        cols: wide,
    });
    grid.advance(text.replace(char::is_control, "").as_bytes());
    let width = grid.cursor().col.min(cols).max(1);
    (grid.screen().rows()[0].clone(), width)
}

impl Builder<'_> {
    /// Призрачный суффикс автоподсказки справа от курсора в цвете `ansi[8]`.
    pub(crate) fn ghost(&mut self, term: &Terminal, text: &str) {
        let cursor = term.cursor();
        let Some(first) = term.screen().rows().first() else {
            return;
        };
        let cols = first.cells.len();
        if cursor.col >= cols || text.is_empty() {
            return;
        }
        let available = cols - cursor.col;
        let (row, width) = layout(text, available);
        let color = self.look.ansi[8];
        let mut run = Run::default();
        for (offset, cell) in row.cells.iter().take(width).enumerate() {
            if !cell.style.flags.contains(Flags::WIDE_TAIL) && cursor.col + offset < cols {
                self.text_cell(
                    &mut run,
                    cell,
                    None,
                    color,
                    (cursor.row, cursor.col + offset),
                    false,
                );
            }
        }
        self.flush(&mut run, cursor.row);
    }

    pub(crate) fn preedit(&mut self, term: &Terminal, text: &str) {
        let cursor = term.cursor();
        let Some(first) = term.screen().rows().first() else {
            return;
        };
        let cols = first.cells.len();
        if cols == 0 {
            return;
        }
        let (row, width) = layout(text, cols);
        // у правого края сдвигаем влево, чтобы набор был виден целиком
        let start = cursor.col.min(cols.saturating_sub(width));
        self.preedit_box(cursor.row, start, width);
        let mut run = Run::default();
        for (col, cell) in row.cells.iter().take(width).enumerate() {
            if !cell.style.flags.contains(Flags::WIDE_TAIL) {
                self.text_cell(
                    &mut run,
                    cell,
                    None,
                    self.look.foreground,
                    (cursor.row, start + col),
                    false,
                );
            }
        }
        self.flush(&mut run, cursor.row);
    }

    // фон и подчёркивание под набираемым текстом
    fn preedit_box(&mut self, row: usize, col: usize, width: usize) {
        let Metrics {
            cell_width,
            cell_height,
            line_thickness,
            ..
        } = self.fonts.metrics();
        let origin = self.origin(row, col);
        let size = [(width as u32 * cell_width) as f32, cell_height as f32];
        self.quads
            .push(Quad::solid(origin, size, self.look.selection));
        let line = [origin[0], origin[1] + size[1] - line_thickness as f32];
        let thin = [size[0], line_thickness as f32];
        self.quads
            .push(Quad::solid(line, thin, self.look.foreground));
    }
}

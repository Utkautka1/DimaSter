//! Двунаправленный текст: в какой колонке рисовать каждую клетку строки.
//!
//! Сетка хранит символы в логическом порядке; переставляются только клетки
//! при отрисовке, направление абзаца всегда слева направо.

use dimaster_grid::Cell;
use unicode_bidi::{BidiInfo, Level};

// иврит, арабский и их презентационные формы
fn is_rtl(ch: char) -> bool {
    matches!(ch, '\u{0590}'..='\u{08ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')
        || matches!(ch, '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
}

/// `result[логическая колонка] = видимая колонка`; `None`, если RTL в строке нет.
pub(crate) fn visual_columns(cells: &[Cell]) -> Option<Vec<usize>> {
    if !cells.iter().any(|c| is_rtl(c.ch)) {
        return None;
    }
    let text: String = cells.iter().map(|c| c.ch).collect();
    let info = BidiInfo::new(&text, Some(Level::ltr()));
    let starts: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let mut columns: Vec<usize> = (0..cells.len()).collect();
    let mut visual = 0;
    for paragraph in &info.paragraphs {
        let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
        for run in runs {
            let first = starts.partition_point(|&at| at < run.start);
            let last = starts.partition_point(|&at| at < run.end);
            let reversed = levels[run.start].is_rtl();
            assign_run(cells, &mut columns, first..last, reversed, &mut visual);
        }
    }
    Some(columns)
}

fn assign_reverse(
    cells: &[Cell],
    columns: &mut [usize],
    range: std::ops::Range<usize>,
    visual: &mut usize,
) {
    let mut i = range.end;
    while i > range.start {
        i -= 1;
        if i > range.start
            && cells[i]
                .style
                .flags
                .contains(dimaster_grid::Flags::WIDE_TAIL)
        {
            i -= 1;
            columns[i] = *visual;
            columns[i + 1] = *visual + 1;
            *visual += 2;
        } else {
            columns[i] = *visual;
            *visual += 1;
        }
    }
}

fn assign_run(
    cells: &[Cell],
    columns: &mut [usize],
    range: std::ops::Range<usize>,
    reversed: bool,
    visual: &mut usize,
) {
    if reversed {
        return assign_reverse(cells, columns, range, visual);
    }
    for col in &mut columns[range] {
        *col = *visual;
        *visual += 1;
    }
}

#[cfg(test)]
mod tests {
    use dimaster_grid::Style;

    use super::*;

    fn map(text: &str) -> Option<Vec<usize>> {
        let cells: Vec<_> = text
            .chars()
            .map(|c| Cell::new(c, Style::default()))
            .collect();
        visual_columns(&cells)
    }

    #[test]
    fn hebrew_run_is_reversed_inside_latin_line() {
        assert_eq!(map("ab אבג cd"), Some(vec![0, 1, 2, 5, 4, 3, 6, 7, 8]));
        assert_eq!(map("plain"), None);
    }
}

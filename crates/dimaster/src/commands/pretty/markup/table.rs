//! Таблицы Markdown: столбцы выравниваются по самой длинной ячейке.

use super::{Paint, inline};

// `|` внутри кода и после `\` столбцы не делит
fn cells(row: &str) -> Vec<String> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = row.strip_suffix('|').unwrap_or(row);
    let mut out = vec![String::new()];
    let (mut code, mut escaped) = (false, false);
    for c in row.chars() {
        code ^= c == '`';
        if c == '|' && !code && !escaped {
            out.push(String::new());
        } else if let Some(cell) = out.last_mut() {
            if c == '|' && escaped {
                cell.pop();
            }
            cell.push(c);
        }
        escaped = c == '\\';
    }
    out.iter().map(|cell| cell.trim().to_owned()).collect()
}

fn is_rule(row: &[String]) -> bool {
    row.iter()
        .all(|c| c.contains('-') && c.chars().all(|c| c == '-' || c == ':'))
}

// ширина без управляющих последовательностей и знаков разметки
fn visible(paint: Paint<'_>, cell: &str) -> usize {
    let plain = Paint {
        colored: false,
        ..paint
    };
    inline(plain, cell).chars().count()
}

fn widths(paint: Paint<'_>, rows: &[Vec<String>]) -> Vec<usize> {
    let mut widths: Vec<usize> = Vec::new();
    for row in rows.iter().filter(|row| !is_rule(row)) {
        widths.resize(widths.len().max(row.len()), 0);
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(visible(paint, cell));
        }
    }
    widths
}

fn rule(paint: Paint<'_>, widths: &[usize]) -> String {
    let dashes: Vec<String> = widths.iter().map(|w| "─".repeat(*w)).collect();
    paint.apply("gutter", &dashes.join("─┼─"))
}

fn line(paint: Paint<'_>, row: &[String], widths: &[usize]) -> String {
    let separator = format!(" {} ", paint.apply("gutter", paint.symbol("gutter")));
    let padded = row
        .iter()
        .zip(widths)
        .enumerate()
        .map(|(i, (cell, width))| {
            // последний столбец не дополняется, чтобы не было хвостовых пробелов
            let space = match i + 1 == row.len() {
                true => 0,
                false => width.saturating_sub(visible(paint, cell)),
            };
            format!("{}{}", inline(paint, cell), " ".repeat(space))
        });
    padded.collect::<Vec<_>>().join(&separator)
}

pub(super) fn render(paint: Paint<'_>, source: &[String]) -> Vec<String> {
    let rows: Vec<Vec<String>> = source.iter().map(|row| cells(row)).collect();
    let widths = widths(paint, &rows);
    let shown = rows.iter().map(|row| match is_rule(row) {
        true => rule(paint, &widths),
        false => line(paint, row, &widths),
    });
    shown.collect()
}

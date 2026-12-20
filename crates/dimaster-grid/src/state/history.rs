//! Оценка памяти строк истории для лимитов и тестов.

use crate::{Cell, Placement, Row};

/// Оценочный размер строки в куче и структуре (в байтах).
pub(crate) fn row_heap_bytes(row: &Row) -> usize {
    let extras: usize = row
        .extras
        .iter()
        .map(|(_, s)| size_of::<(u16, String)>() + s.capacity())
        .sum();
    let clip = row
        .clip
        .as_ref()
        .map_or(0, |t| t.capacity() * size_of::<Cell>());
    size_of::<Row>()
        + row.cells.capacity() * size_of::<Cell>()
        + extras
        + row.images.capacity() * size_of::<Placement>()
        + clip
}

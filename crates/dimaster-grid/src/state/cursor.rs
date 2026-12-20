//! Позиция печати и всё, что сохраняется вместе с ней (DECSC).

use crate::Style;
use crate::charset::Charsets;

/// Курсор экрана.
#[derive(Debug, Default, Clone, Copy)]
pub struct Cursor {
    /// Индекс строки курсора на активном экране (с 0).
    pub row: usize,
    /// Индекс колонки курсора на активном экране (с 0).
    pub col: usize,
    /// Текущий стиль для вновь печатаемых символов.
    pub style: Style,
    // отложенный перенос: символ в последней колонке не двигает курсор сразу
    pub(crate) pending_wrap: bool,
    pub(crate) charsets: Charsets,
}

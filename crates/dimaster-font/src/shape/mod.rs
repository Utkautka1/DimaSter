//! Шейпинг строк через `rustybuzz` (лигатуры, BiDi, комбинируемые знаки).

pub(crate) mod shape;

pub use shape::{GlyphId, ShapedGlyph};

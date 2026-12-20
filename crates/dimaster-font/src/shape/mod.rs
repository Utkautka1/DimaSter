//! Шейпинг строк через `rustybuzz` (лигатуры, BiDi, комбинируемые знаки).

pub(crate) mod run;

pub use run::{GlyphId, ShapedGlyph};

//! Шрифты: поиск в системе, шейпинг и растеризация глифов.
//!
//! Растеризатор контуров свой, шейпинг делает `rustybuzz` (лигатуры, арабская
//! вязь), цветные эмодзи берутся из PNG-растров таблицы CBDT.

mod discover;
mod raster;
mod shape;

pub(crate) use discover::system;
pub(crate) use raster::{color, colr, sprite};

pub use raster::Bitmap;
pub use shape::{GlyphId, ShapedGlyph};
pub use system::{FontError, FontSystem, Metrics};

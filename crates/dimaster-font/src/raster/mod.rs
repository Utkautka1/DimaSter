//! Растеризация контуров, цветных эмодзи (`COLR`/`CBDT`) и спрайтов.

pub(crate) mod color;
pub(crate) mod colr;
pub(crate) mod glyph;
pub(crate) mod sprite;

pub use glyph::Bitmap;
pub(crate) use glyph::*;

//! Растеризация контуров, цветных эмодзи (`COLR`/`CBDT`) и спрайтов.

pub(crate) mod color;
pub(crate) mod colr;
pub(crate) mod raster;
pub(crate) mod sprite;

pub(crate) use raster::*;
pub use raster::Bitmap;

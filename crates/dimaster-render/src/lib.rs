//! Отрисовка терминала на GPU или процессором.
//!
//! Кадр — это список прямоугольников одного вида (фон, глиф из атласа, линия),
//! который рисуется одним instanced-вызовом. Сборка списка отделена от wgpu,
//! поэтому проверяется тестами без видеокарты.

mod appearance;
mod atlas;
mod bidi;
mod cpu;
mod cursor;
#[cfg(feature = "gpu")]
mod custom_shader;
#[doc(hidden)]
pub mod damage;
#[doc(hidden)]
pub mod frame;
mod gpu;
mod images;
pub mod lua_renderer;
mod overlay;
mod palette;
#[cfg(feature = "gpu")]
mod pipeline;
mod preedit;
#[doc(hidden)]
pub mod raster;
mod scene;
#[cfg(test)]
mod scenes;
mod text;
#[cfg(feature = "gpu")]
mod textures;
mod underline;
mod wayland;
mod x11;

pub use appearance::{Appearance, CursorLook};
#[cfg(feature = "gpu")]
pub use custom_shader::validate_wgsl;
pub use atlas::init_atlas_size;
pub use frame::{CellOverride, Viewport};
pub use gpu::{RenderError, Renderer};
pub use lua_renderer::{CustomFrameRenderer, FrameBuffer, SceneQuad};
pub use overlay::{Label, Rect, Stroke};

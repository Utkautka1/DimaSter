//! Отрисовка терминала на GPU или процессором.
//!
//! Кадр — это список прямоугольников одного вида (фон, глиф из атласа, линия),
//! который рисуется одним instanced-вызовом. Сборка списка отделена от wgpu,
//! поэтому проверяется тестами без видеокарты.

mod backend;
mod scene;
mod text;

#[doc(hidden)]
pub use backend::cpu::damage;
pub use backend::cpu::lua_renderer;
#[doc(hidden)]
pub use backend::cpu::raster;
#[cfg(feature = "gpu")]
pub use backend::gpu::custom_shader::validate_wgsl;
pub use backend::{RenderError, Renderer};
pub use scene::appearance::{Appearance, CursorLook};
#[doc(hidden)]
pub use scene::frame;
pub use scene::frame::{CellOverride, Viewport};
pub use scene::overlay::{Label, Rect, Stroke};
pub use text::atlas::init_atlas_size;

pub use backend::cpu::lua_renderer::{CustomFrameRenderer, FrameBuffer, SceneQuad};

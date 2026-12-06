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
mod custom_shader;
mod damage;
mod frame;
mod gpu;
mod images;
mod overlay;
mod palette;
mod pipeline;
mod preedit;
mod raster;
mod scene;
#[cfg(test)]
mod scenes;
mod text;
mod textures;
mod underline;
mod wayland;

pub use appearance::{Appearance, CursorLook};
pub use custom_shader::validate_wgsl;
pub use frame::{CellOverride, Viewport};
pub use gpu::{RenderError, Renderer};
pub use overlay::{Label, Rect, Stroke};
// приложению нужно создать поверхность окна той же версией wgpu
pub use wgpu;

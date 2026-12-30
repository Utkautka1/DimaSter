//! Реализации вывода кадров и выбор активного бэкенда.

pub mod cpu;
#[cfg(feature = "gpu")]
pub mod gpu;

mod renderer;

pub(crate) use renderer::fail;
pub use renderer::{RenderError, Renderer};

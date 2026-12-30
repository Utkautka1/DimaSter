//! Настройки внешнего вида, окна, шрифтов и отображаемых элементов.

pub(crate) mod color;
pub(crate) mod cursor;
pub(crate) mod macos;
pub(crate) mod palette;

pub use macos::{MacosConfig, MacosTitlebar, OptionAsAlt};
pub(crate) mod renderer;
pub(crate) mod skins;
pub(crate) mod styles;
pub(crate) mod styles_user;
pub(crate) mod theme;
pub(crate) mod ui;
pub(crate) mod widgets;
pub(crate) mod window;

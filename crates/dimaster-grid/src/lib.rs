//! Состояние экрана терминала: сетка ячеек, курсор, история и режимы.
//!
//! [`Terminal`] принимает байты программы и меняет экран. Ответы на запросы
//! (DA, DSR) копятся в буфере — их надо отправить обратно в PTY, иначе
//! fish и nvim будут ждать их при старте.

mod graphics;
mod parser;
mod state;

pub(crate) use parser::{charset, command, extensions, keyboard, modes, sgr, untrusted};
pub(crate) use state::screen;
pub(crate) use state::{
    cell, colors, cursor, history, hyperlink, reflow, row, search, selection, terminal,
};

pub use cell::{Cell, Color, Flags, Style, Underline};
pub use colors::{ColorOverrides, DefaultColors};
pub use command::{Finished, SmartOptions, describe_exit};
pub use cursor::Cursor;
pub use extensions::{Policy, Progress};
pub use graphics::{
    DecodedImage, PLACEHOLDER_CHAR, Picture, PlaceholderCell, Placement, SlowImage,
    VirtualPlacement, placeholder_info,
};
pub use modes::{CursorShape, Modes};
pub use regex::Regex;
pub use row::{PromptMark, Row};
pub use screen::Screen;
pub use search::{Match, is_web_address, search_pattern};
pub use selection::{Point, Selection, SelectionKind, Span};
pub use terminal::{Size, Terminal};

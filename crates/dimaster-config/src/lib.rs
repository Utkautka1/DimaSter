//! Настройки терминала: Lua-конфиг, темы и импорт из других терминалов.
//!
//! Конфиг — обычная Lua-программа, возвращающая таблицу, поэтому в нём можно
//! писать условия и функции. Крейт отдаёт приложению уже проверенные данные:
//! Lua не протекает дальше этой границы.

mod color;
mod config;
mod containers;
mod context;
mod cursor;
mod editing;
mod fetch;
mod fetch_picture;
mod files;
mod guard;
mod help;
pub mod import;
mod keys;
mod lang;
mod limits;
mod load;
mod load_keys;
mod load_smart;
mod load_ui;
mod migrate;
mod monitor;
mod native;
mod palette_defaults;
mod palette_layout;
mod photo;
mod plugins;
mod programs;
mod project;
mod project_defaults;
mod scaffold;
mod skins;
mod smart;
mod snippets;
mod styles;
mod theme;
mod tools;
mod tuning;
mod ui;
mod view_output;
mod viewer;
mod vim;
mod widgets;
mod window;

pub use color::parse_color;
pub use config::{Config, CopyOnSelect, CursorStyle};
pub use containers::{Docker, DockerCommand, DockerSettings, DockerTiming};
pub use cursor::CursorLook;
pub use editing::Editing;
pub use fetch::{DEFAULT_FETCH, Layout, fetch_color, run_fetch};
pub use fetch_picture::{PicturePosition, PictureStyle};
pub use files::Files;
pub use guard::{Guard, GuardRule};
pub use help::Help;
pub use keys::{Action, Binding, Chord, Mods};
pub use lang::translations;
pub use load::{ConfigError, config_dir, load, load_with, parse, parse_with};
pub use migrate::migrate;
pub use monitor::Monitor;
pub use native::Native;
pub use palette_layout::{PaletteItem, PaletteLayout, PaletteSection};
pub use photo::photo_theme;
pub use plugins::{BarStyle, Segment, StatusBar, StatusLine};
pub use plugins::{Effect, Plugins, Snapshot};
pub use plugins::{Paint, Shape};
pub use programs::{Bell, Programs};
pub use project::Project;
pub use scaffold::{File, preset, scaffold};
pub use skins::{Skin, skin_literal, skins, theme_literal};
pub use smart::Smart;
pub use snippets::Snippet;
pub use styles::{Scene, Style, style, style_bar, styles};
pub use theme::{Theme, builtin_names};
pub use tools::Tools;
pub use tuning::Tuning;
pub use ui::{
    Align, Anchor, HistoryStyle, Marks, MonitorStyle, NoticeStyle, PaletteStyle, PanelStyle, Strip,
};
pub use ui::{IconStyle, Texts, TitleButton, TitleStyle, Ui, WindowButton};
pub use view_output::ViewOutput;
pub use viewer::{ViewColor, ViewColors, ViewColumn, ViewSettings, Viewer};
pub use vim::{Vim, VimKey, VimPress};
pub use widgets::Widgets;
pub use window::{Decorations, Effects, WindowConfig};

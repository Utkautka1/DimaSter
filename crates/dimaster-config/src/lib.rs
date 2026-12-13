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
mod files;
mod guard;
mod help;
pub mod import;
mod keys;
mod lang;
mod limits;
pub mod lua_renderer;
mod load;
mod migrate;
mod monitor;
mod monitor_lua;
mod native;
mod palette;
mod photo;
mod plugins;
mod programs;
mod renderer;
mod project;
mod scaffold;
mod skins;
mod smart;
mod snippets;
mod styles;
mod styles_user;
mod theme;
mod tools;
mod tools_lua;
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
pub use fetch::picture::{PicturePosition, PictureStyle};
pub use fetch::{DEFAULT_FETCH, Layout, fetch_color, run_fetch};
pub use files::Files;
pub use guard::{Guard, GuardRule};
pub use help::Help;
pub use keys::{Action, Binding, Chord, Mods};
pub use lang::translations;
pub use load::{ConfigError, config_dir, load, load_with, parse, parse_with, resolve_config_file};
pub use migrate::migrate;
pub use monitor::Monitor;
pub use monitor_lua::{TopLua, TopProcessInfo};
pub use native::Native;
pub use palette::{PaletteItem, PaletteLayout, PaletteSection};
pub use photo::photo_theme;
pub use plugins::{BarStyle, Segment, StatusBar, StatusLine};
pub use plugins::{
    CellPatch, CellSnapshot, CursorInfo, Effect, GridSize, InputDecision, KeyDecision,
    KeyHookEvent, OutputRule, PickItem, Plugins, RowSnapshot, Snapshot, SpawnRequest, SpawnResult,
    ThemeSnapshot,
};
pub use plugins::{Paint, Shape};
pub use programs::{Bell, Programs};
pub use project::Project;
pub use scaffold::{File, preset, scaffold, scaffold_minimal};
pub use skins::{Skin, skin_literal, skins, theme_literal};
pub use smart::Smart;
pub use snippets::Snippet;
pub use styles::{Scene, Style, style, style_bar, styles};
pub use styles_user::{StyleSpec, UserStyle, user_styles};
pub use theme::{Theme, builtin_names};
pub use lua_renderer::LuaFrameRenderer;
pub use renderer::{
    RenderDamageConfig, RenderGlyphsConfig, RenderImagesConfig, RenderPixelsConfig, RendererConfig,
};
pub use tools::Tools;
pub use tools_lua::{ListEntryHook, ToolsLua};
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

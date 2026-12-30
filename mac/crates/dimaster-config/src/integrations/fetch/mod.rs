//! Оформление `fetch` на Lua: Rust передаёт факты, скрипт возвращает макет.

pub(crate) mod picture;

use dimaster_i18n::tr;
use std::path::{Path, PathBuf};

use mlua::{Lua, Table};

use self::picture::PictureStyle;
use crate::load::expand;
use crate::{ConfigError, context};

/// Встроенный сценарий; им же заполняется пользовательский `fetch.lua`.
pub const DEFAULT_FETCH: &str = include_str!("../scaffold/files/fetch.lua");

const COLORS: [(&str, &str); 20] = [
    ("black", "30"),
    ("red", "31"),
    ("green", "32"),
    ("yellow", "33"),
    ("blue", "34"),
    ("magenta", "35"),
    ("cyan", "36"),
    ("white", "37"),
    ("bright_black", "90"),
    ("bright_red", "91"),
    ("bright_green", "92"),
    ("bright_yellow", "93"),
    ("bright_blue", "94"),
    ("bright_magenta", "95"),
    ("bright_cyan", "96"),
    ("bright_white", "97"),
    ("bold", "1"),
    ("dim", "2"),
    ("italic", "3"),
    ("underline", "4"),
];

/// Что напечатать: строки сведений и логотип слева от них.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// Строки сведений справа от логотипа.
    pub lines: Vec<String>,
    /// Строки текстового/ASCII логотипа.
    pub logo: Vec<String>,
    /// Картинка вместо текстового логотипа.
    pub image: Option<PathBuf>,
    /// Папка: картинка берётся случайно при каждом запуске.
    pub random: Option<PathBuf>,
    /// Параметры отображения картинки.
    pub picture: PictureStyle,
    /// Ширина колонки логотипа в ячейках.
    pub logo_width: usize,
}

/// Код цвета ANSI по имени из `color()`.
pub fn fetch_color(name: &str) -> &'static str {
    COLORS.iter().find(|c| c.0 == name).map_or("0", |c| c.1)
}

// сброс после каждого куска; вложенный color("bold", color(..)) тоже работает
fn paint(lua: &Lua, (name, text): (String, String)) -> mlua::Result<mlua::LuaString> {
    if let Some(rgb) = crate::parse_color(&name) {
        let (r, g, b) = ((rgb >> 16) & 0xff, (rgb >> 8) & 0xff, rgb & 0xff);
        return lua.create_string(format!("\x1b[38;2;{r};{g};{b}m{text}\x1b[0m"));
    }
    let code = fetch_color(&name);
    lua.create_string(format!("\x1b[{code}m{text}\x1b[0m"))
}

fn bar_graph(_: &Lua, (pct, width): (f64, Option<usize>)) -> mlua::Result<String> {
    let w = width.unwrap_or(10).clamp(2, 60);
    let share = (pct.clamp(0.0, 100.0) / 100.0 * w as f64).round() as usize;
    Ok(format!("[{}{}]", "#".repeat(share), "-".repeat(w - share)))
}

fn prepare(lua: &Lua, facts: &[(&str, Option<String>)]) -> mlua::Result<()> {
    let info = lua.create_table()?;
    for (name, value) in facts {
        if let Some(value) = value {
            info.set(*name, value.as_str())?;
        }
    }
    lua.globals().set("info", info)?;
    let translate = lua.create_function(|_, text: String| Ok(tr(&text)))?;
    lua.globals().set("tr", translate)?;
    lua.globals().set("bar", lua.create_function(bar_graph)?)?;
    lua.globals().set("color", lua.create_function(paint)?)
}

/// Выполняет сценарий; `directory` открывает ему `require` и контекст.
pub fn run_fetch(
    source: &str,
    directory: Option<&Path>,
    facts: &[(&str, Option<String>)],
) -> Result<Layout, ConfigError> {
    let lua = Lua::new();
    crate::context::guard_lua(&lua, 2000)?;
    if let Some(directory) = directory {
        context::install(&lua, directory)?;
    }
    prepare(&lua, facts)?;
    let table: Table = lua.load(source).set_name("fetch.lua").eval()?;
    layout(&table)
}

fn layout(table: &Table) -> Result<Layout, ConfigError> {
    let list = |key| {
        table
            .get::<Option<Vec<String>>>(key)
            .map(Option::unwrap_or_default)
    };
    let path = |key| table.get::<Option<String>>(key).map(|p| p.map(expand));
    Ok(Layout {
        lines: list("lines")?,
        logo: list("logo")?,
        image: path("image")?,
        random: path("random")?,
        picture: self::picture::parse(table.get("picture")?)?,
        logo_width: table
            .get::<Option<usize>>("logo_width")?
            .unwrap_or(22)
            .min(dimaster_limits::FETCH_LOGO_WIDTH_MAX.size()),
    })
}

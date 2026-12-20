//! Загрузка пользовательских стилей витрины из `~/.config/dimaster/styles/*.lua`.
//!
//! Пользовательский файл возвращает либо полную таблицу стиля
//! `{ title, scene, shade, prompt, statusbar, settings }`, либо саму таблицу настроек.

use std::path::Path;

use mlua::{Lua, Table, Value};

use crate::styles::{Scene, Style};
use crate::{Theme, context};

/// Пользовательский стиль витрины из каталога настроек.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserStyle {
    /// Машинный идентификатор (имя файла без `.lua`).
    pub id: String,
    /// Отображаемое название стиля.
    pub title: String,
    /// Таблица настроек в виде литерала Lua.
    pub literal: String,
    /// Приглашение starship для стиля.
    pub prompt: String,
    /// Фоновая сцена за текстом.
    pub scene: Scene,
    /// Заметность фона в процентах (0..=90).
    pub shade: u8,
    /// Необязательный Lua-код строки статуса.
    pub statusbar: Option<String>,
}

/// Встроенный или пользовательский стиль витрины.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StyleSpec {
    /// Встроенный стиль.
    BuiltIn(&'static Style),
    /// Пользовательский стиль из каталога настроек.
    Custom(UserStyle),
}

impl StyleSpec {
    /// Возвращает идентификатор стиля.
    pub fn id(&self) -> &str {
        match self {
            Self::BuiltIn(s) => s.id,
            Self::Custom(s) => &s.id,
        }
    }

    /// Возвращает отображаемое название стиля.
    pub fn title(&self) -> &str {
        match self {
            Self::BuiltIn(s) => s.title,
            Self::Custom(s) => &s.title,
        }
    }

    /// Возвращает литерал Lua с настройками стиля.
    pub fn literal(&self) -> &str {
        match self {
            Self::BuiltIn(s) => s.literal,
            Self::Custom(s) => &s.literal,
        }
    }

    /// Возвращает фоновую сцену стиля.
    pub fn scene(&self) -> Scene {
        match self {
            Self::BuiltIn(s) => s.scene,
            Self::Custom(s) => s.scene,
        }
    }

    /// Возвращает заметность фона в процентах.
    pub fn shade(&self) -> u8 {
        match self {
            Self::BuiltIn(s) => s.shade,
            Self::Custom(s) => s.shade,
        }
    }

    /// Возвращает шаблон приглашения starship.
    pub fn prompt(&self) -> &str {
        match self {
            Self::BuiltIn(s) => s.prompt,
            Self::Custom(s) => &s.prompt,
        }
    }

    /// Возвращает Lua-исходник строки статуса для заданной палитры.
    pub fn statusbar_source(&self, theme: &Theme) -> String {
        match self {
            Self::BuiltIn(s) => crate::styles::style_bar(s, theme),
            Self::Custom(s) => match &s.statusbar {
                Some(code) => code.clone(),
                None => crate::styles::style_bar_for(&s.id, theme),
            },
        }
    }
}

fn parse_scene(name: &str) -> Scene {
    match name.trim().to_ascii_lowercase().as_str() {
        "blobs" => Scene::Blobs,
        "grid" => Scene::Grid,
        "scanlines" => Scene::Scanlines,
        "waves" => Scene::Waves,
        "sunset" => Scene::Sunset,
        "city" => Scene::City,
        "petals" => Scene::Petals,
        _ => Scene::None,
    }
}

fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn table_literal(table: &Table, depth: u8) -> Option<String> {
    let mut parts = Vec::new();
    for v in table.sequence_values::<Value>().flatten() {
        parts.push(lua_literal(v, depth + 1)?);
    }
    for (k, v) in table.pairs::<Value, Value>().flatten() {
        if let Value::String(ks) = k
            && let Ok(key) = ks.to_str()
        {
            parts.push(format!("[{}]={}", quote(&key), lua_literal(v, depth + 1)?));
        }
    }
    Some(format!("{{{}}}", parts.join(",")))
}

/// Сериализует примитивные значения и таблицы Lua обратно в литерал Lua.
pub(crate) fn lua_literal(value: Value, depth: u8) -> Option<String> {
    if depth >= 8 {
        return None;
    }
    match value {
        Value::Boolean(b) => Some(b.to_string()),
        Value::Integer(i) => Some(i.to_string()),
        Value::Number(n) if n.is_finite() => Some(n.to_string()),
        Value::String(s) => s.to_str().ok().map(|t| quote(&t)),
        Value::Table(t) => table_literal(&t, depth),
        _ => None,
    }
}

fn opt_str(table: &Table, key: &str) -> Option<String> {
    table.get::<Option<String>>(key).ok().flatten()
}

fn inject_window_shaders(lua: &Lua, style: &Table, settings: &Value) {
    let Value::Table(root) = settings else { return };
    let window = root
        .get::<Option<Table>>("window")
        .ok()
        .flatten()
        .or_else(|| lua.create_table().ok());
    let Some(window) = window else { return };
    let mut touched = false;
    for key in ["shader", "shader_bg", "shader_animate"] {
        if let Ok(v) = style.get::<Value>(key)
            && !v.is_nil()
            && window.get::<Value>(key).is_ok_and(|cur| cur.is_nil())
        {
            let _ = window.set(key, v);
            touched = true;
        }
    }
    if touched {
        let _ = root.set("window", window);
    }
}

fn from_table(lua: &Lua, id: String, table: &Table) -> Option<UserStyle> {
    let settings = match table.contains_key("settings").unwrap_or(false) {
        true => table.get::<Value>("settings").ok()?,
        false => Value::Table(table.clone()),
    };
    inject_window_shaders(lua, table, &settings);
    let literal = lua_literal(settings, 0)?;
    let title = opt_str(table, "title").unwrap_or_else(|| id.clone());
    let scene_str = opt_str(table, "scene").unwrap_or_default();
    let shade = table
        .get::<Option<u8>>("shade")
        .ok()
        .flatten()
        .unwrap_or(35)
        .min(90);
    let prompt = opt_str(table, "prompt").unwrap_or_default();
    let statusbar = opt_str(table, "statusbar");
    Some(UserStyle {
        id,
        title,
        literal,
        prompt,
        scene: parse_scene(&scene_str),
        shade,
        statusbar,
    })
}

fn load_one(directory: &Path, path: &Path) -> Option<UserStyle> {
    let id = path.file_stem()?.to_str()?.to_owned();
    let source = std::fs::read_to_string(path).ok()?;
    let lua = Lua::new();
    context::guard_lua(&lua, 500).ok()?;
    context::install(&lua, directory).ok()?;
    let table: Table = lua
        .load(source)
        .set_name(path.display().to_string())
        .eval()
        .ok()?;
    from_table(&lua, id, &table)
}

/// Читает пользовательские стили `styles/*.lua` из каталога настроек.
pub fn user_styles(directory: &Path) -> Vec<UserStyle> {
    let Ok(entries) = std::fs::read_dir(directory.join("styles")) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "lua"))
        .collect();
    paths.sort();
    paths
        .iter()
        .filter_map(|p| load_one(directory, p))
        .collect()
}

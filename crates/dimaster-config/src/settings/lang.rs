//! Переводы пользователя: `lang/<код>.lua` в каталоге настроек.

use std::path::Path;

use mlua::{Lua, Table};

use crate::ConfigError;

/// Пары «русская строка — перевод»; нет файла — пустой список.
pub fn translations(directory: &Path, code: &str) -> Result<Vec<(String, String)>, ConfigError> {
    let safe = |c: char| c.is_ascii_alphanumeric() || "_-".contains(c);
    if code.is_empty() || !code.chars().all(safe) {
        return Ok(Vec::new());
    }
    let path = directory.join("lang").join(format!("{code}.lua"));
    let Ok(source) = std::fs::read_to_string(path) else {
        return Ok(Vec::new());
    };
    let lua = Lua::new();
    crate::context::guard_lua(&lua, 1000)?;
    let table: Table = lua.load(source).set_name("lang.lua").eval()?;
    let pairs = table.pairs::<String, String>();
    Ok(pairs.collect::<mlua::Result<_>>()?)
}

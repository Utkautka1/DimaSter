//! Загрузка Lua-конфига `ui/history.lua` с доступом к таблице `theme`.

use dimaster_config::Theme;
use mlua::{Lua, Table, Value};

use super::{FilterMode, HistoryConfig, hex};

/// Применяет Lua-скрипт настроек к `HistoryConfig`.
pub fn apply_lua(cfg: &mut HistoryConfig, source: &str, theme: &Theme) -> mlua::Result<()> {
    let lua = Lua::new();
    let theme_tbl = build_theme_table(&lua, theme)?;
    lua.globals().set("theme", theme_tbl.clone())?;
    let val: Value = lua.load(source).eval()?;
    let table = match val {
        Value::Table(t) => t,
        Value::Function(f) => f.call::<Table>(theme_tbl)?,
        _ => return Ok(()),
    };
    apply_fields(cfg, &table);
    Ok(())
}

fn build_theme_table(lua: &Lua, theme: &Theme) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("bg", hex(theme.background))?;
    t.set("fg", hex(theme.foreground))?;
    let ansi = lua.create_table()?;
    for (i, c) in theme.ansi.iter().enumerate() {
        ansi.set(i + 1, hex(*c))?;
    }
    t.set("ansi", ansi)?;
    Ok(t)
}

fn apply_fields(cfg: &mut HistoryConfig, t: &Table) {
    if let Ok(mode) = t.get::<String>("filter_mode")
        && let Some(parsed) = FilterMode::parse(&mode)
    {
        cfg.filter_mode = parsed;
    }
    if let Ok(n) = t.get::<usize>("max_results") {
        cfg.max_results = n.clamp(10, 10_000);
    }
    if let Ok(n) = t.get::<usize>("max_output_bytes") {
        cfg.max_output_bytes = n;
    }
    set_bool(t, "show_duration", &mut cfg.show_duration);
    set_bool(t, "show_time", &mut cfg.show_time);
    set_str(t, "accent_fg", &mut cfg.accent_fg);
    set_str(t, "muted_fg", &mut cfg.muted_fg);
    set_str(t, "ok_fg", &mut cfg.ok_fg);
    set_str(t, "err_fg", &mut cfg.err_fg);
    set_str(t, "time_fg", &mut cfg.time_fg);
    set_str(t, "select_bg", &mut cfg.select_bg);
}

fn set_str(t: &Table, key: &str, out: &mut String) {
    if let Ok(v) = t.get::<String>(key) {
        *out = v;
    }
}

fn set_bool(t: &Table, key: &str, out: &mut bool) {
    if let Ok(v) = t.get::<bool>(key) {
        *out = v;
    }
}

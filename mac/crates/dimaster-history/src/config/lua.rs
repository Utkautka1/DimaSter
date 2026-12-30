//! Загрузка Lua-конфига `ui/history.lua` с доступом к таблице `theme`.

use dimaster_config::Theme;
use mlua::{Lua, Table, Value};

use super::{FilterMode, HistoryConfig, ListOrder, SearchMode, hex};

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
    apply_toggles(cfg, t);
    apply_modes(cfg, t);
    apply_limits(cfg, t);
    apply_colors(cfg, t);
    apply_texts(cfg, t);
    apply_box_chars(cfg, t);
}

fn apply_toggles(cfg: &mut HistoryConfig, t: &Table) {
    set_bool(t, "enabled", &mut cfg.enabled);
    set_bool(t, "record_enabled", &mut cfg.record_enabled);
    set_bool(t, "inspect_enabled", &mut cfg.inspect_enabled);
    set_bool(t, "output_enabled", &mut cfg.output_enabled);
    set_bool(t, "show_duration", &mut cfg.show_duration);
    set_bool(t, "show_time", &mut cfg.show_time);
    set_bool(t, "show_numbers", &mut cfg.show_numbers);
    set_bool(t, "arrows_edit", &mut cfg.arrows_edit);
    set_bool(t, "capture_output", &mut cfg.capture_output);
    set_bool(t, "up_arrow", &mut cfg.up_arrow);
    set_str(t, "title", &mut cfg.title);
    if let Ok(path) = t.get::<String>("db_path") {
        cfg.db_path = Some(path);
    }
    if let Ok(list) = t.get::<Table>("ignore_commands") {
        cfg.ignore_commands = list.sequence_values::<String>().flatten().collect();
    }
}

fn apply_modes(cfg: &mut HistoryConfig, t: &Table) {
    if let Ok(mode) = t.get::<String>("filter_mode")
        && let Some(parsed) = FilterMode::parse(&mode)
    {
        cfg.filter_mode = parsed;
    }
    if let Ok(sm) = t.get::<String>("search_mode")
        && let Some(parsed) = SearchMode::parse(&sm)
    {
        cfg.search_mode = parsed;
    }
    if let Ok(order) = t.get::<String>("list_order")
        && let Some(parsed) = ListOrder::parse(&order)
    {
        cfg.list_order = parsed;
    }
}

fn apply_limits(cfg: &mut HistoryConfig, t: &Table) {
    set_usize(t, "max_results", &mut cfg.max_results, 10, 50_000);
    set_usize(t, "max_inspect_rows", &mut cfg.max_inspect_rows, 10, 10_000);
    set_usize(t, "stats_top_limit", &mut cfg.stats_top_limit, 1, 500);
    set_usize(t, "list_page_step", &mut cfg.list_page_step, 1, 200);
    set_usize(t, "output_page_step", &mut cfg.output_page_step, 1, 500);
    set_usize(
        t,
        "max_output_bytes",
        &mut cfg.max_output_bytes,
        0,
        16_777_216,
    );
}

fn apply_colors(cfg: &mut HistoryConfig, t: &Table) {
    set_str(t, "accent_fg", &mut cfg.accent_fg);
    set_str(t, "muted_fg", &mut cfg.muted_fg);
    set_str(t, "ok_fg", &mut cfg.ok_fg);
    set_str(t, "err_fg", &mut cfg.err_fg);
    set_str(t, "time_fg", &mut cfg.time_fg);
    set_str(t, "select_bg", &mut cfg.select_bg);
}

fn apply_texts(cfg: &mut HistoryConfig, root: &Table) {
    let Ok(t) = root.get::<Table>("texts") else {
        return;
    };
    set_str(&t, "search_hint", &mut cfg.texts.search_hint);
    set_str(&t, "inspect_hint", &mut cfg.texts.inspect_hint);
    set_str(&t, "output_hint", &mut cfg.texts.output_hint);
    set_str(&t, "selected_title", &mut cfg.texts.selected_title);
    set_str(&t, "output_title", &mut cfg.texts.output_title);
    set_str(&t, "copied_notice", &mut cfg.texts.copied_notice);
    set_str(&t, "deleted_notice", &mut cfg.texts.deleted_notice);
}

fn apply_box_chars(cfg: &mut HistoryConfig, root: &Table) {
    let Ok(t) = root.get::<Table>("box_chars") else {
        return;
    };
    set_char(&t, "top_left", &mut cfg.box_chars.top_left);
    set_char(&t, "top_right", &mut cfg.box_chars.top_right);
    set_char(&t, "bottom_left", &mut cfg.box_chars.bottom_left);
    set_char(&t, "bottom_right", &mut cfg.box_chars.bottom_right);
    set_char(&t, "horizontal", &mut cfg.box_chars.horizontal);
    set_char(&t, "vertical", &mut cfg.box_chars.vertical);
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

fn set_usize(t: &Table, key: &str, out: &mut usize, min: usize, max: usize) {
    if let Ok(v) = t.get::<usize>(key) {
        *out = v.clamp(min, max);
    }
}

fn set_char(t: &Table, key: &str, out: &mut char) {
    if let Ok(s) = t.get::<String>(key)
        && let Some(ch) = s.chars().next()
    {
        *out = ch;
    }
}

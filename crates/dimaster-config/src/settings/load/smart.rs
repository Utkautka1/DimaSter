//! Разбор таблицы `smart`.

use mlua::Table;

use crate::{ConfigError, Smart, parse_color};

fn set<T: mlua::FromLua>(table: &Table, key: &str, target: &mut T) -> mlua::Result<()> {
    if let Some(value) = table.get::<Option<T>>(key)? {
        *target = value;
    }
    Ok(())
}

fn texts(table: &Table, smart: &mut Smart) -> mlua::Result<()> {
    set(table, "ok", &mut smart.ok)?;
    set(table, "empty", &mut smart.empty)?;
    set(table, "errors", &mut smart.errors)?;
    set(table, "reset_on_prompt", &mut smart.reset_on_prompt)?;
    set(
        table,
        "reset_leave_alternate",
        &mut smart.reset_leave_alternate,
    )?;
    set(table, "reset_notice", &mut smart.ui.reset_notice)?;
    set(table, "error_block", &mut smart.ui.error_block)?;
    set(table, "error_block_width", &mut smart.ui.error_block_width)?;
    set(table, "explain_text", &mut smart.ui.explain_text)?;
    set(table, "explain_empty", &mut smart.ui.explain_empty)?;
    set(table, "search_tools", &mut smart.search_tools)
}

fn reactions(table: &Table, smart: &mut Smart) -> mlua::Result<()> {
    set(table, "integration", &mut smart.integration)?;
    set(table, "startup_fetch", &mut smart.startup_fetch)?;
    set(table, "fetch_early", &mut smart.fetch_early)?;
    set(table, "syntax_highlight", &mut smart.syntax_highlight)?;
    set(table, "color_ls", &mut smart.color_ls)?;
    set(table, "color_nano", &mut smart.color_nano)?;
    set(table, "autosuggest", &mut smart.autosuggest)?;
    set(table, "autopair", &mut smart.autopair)?;
    set(table, "not_found", &mut smart.not_found)?;
    set(table, "long_command", &mut smart.long_command)?;
    set(table, "glow", &mut smart.glow)?;
    set(table, "notify", &mut smart.notify)?;
    set(table, "double_alt_sudo", &mut smart.double_alt_sudo)
}

pub(crate) fn apply(table: &Table, smart: &mut Smart) -> Result<(), ConfigError> {
    texts(table, smart)?;
    reactions(table, smart)?;
    if let Some(text) = table.get::<Option<String>>("glow_color")? {
        smart.glow_color =
            parse_color(&text).ok_or_else(|| ConfigError::new("glow_color", &text))?;
    }
    if let Some(text) = table.get::<Option<String>>("error_block_color")? {
        let color =
            parse_color(&text).ok_or_else(|| ConfigError::new("error_block_color", &text))?;
        smart.ui.error_block_color = Some(color);
    }
    smart.ui.error_block_width = smart.ui.error_block_width.clamp(1, 16);
    smart.long_command = smart.long_command.max(0.0);
    Ok(())
}

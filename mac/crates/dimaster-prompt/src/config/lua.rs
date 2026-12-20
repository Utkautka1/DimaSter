//! Загрузка Lua-конфига `ui/prompt.lua` с полной кастомизацией.
//!
//! Скрипт получает глобальную таблицу `theme` (`bg`, `fg`, `ansi`) и может
//! вернуть либо таблицу настроек, либо функцию `function(theme) return {...} end`.

use crate::context::Context;
use dimaster_config::Theme;
use mlua::{Function, Lua, Table, Value};

use super::defaults::hex;
use super::{GitStatusSymbols, ModuleStyle, PromptConfig};

/// Применяет Lua-файл настроек приглашения к `cfg`.
pub fn apply_lua(cfg: &mut PromptConfig, source: &str, theme: &Theme) -> mlua::Result<()> {
    let lua = Lua::new();
    let theme_tbl = build_theme_table(&lua, theme)?;
    lua.globals().set("theme", theme_tbl.clone())?;
    let val: Value = lua.load(source).eval()?;
    let table = match val {
        Value::Table(t) => t,
        Value::Function(f) => f.call::<Table>(theme_tbl)?,
        _ => return Ok(()),
    };
    apply_root(cfg, &table);
    Ok(())
}

/// Вызывает пользовательский Lua-хук `render(ctx, theme)`, если он задан в `ui/prompt.lua`.
///
/// Возвращает `Some(строка)`, когда скрипт полностью берёт отрисовку на себя.
pub fn eval_custom_render(source: &str, ctx: &Context, theme: &Theme) -> Option<String> {
    let lua = Lua::new();
    let theme_tbl = build_theme_table(&lua, theme).ok()?;
    let ctx_tbl = build_context_table(&lua, ctx).ok()?;
    lua.globals().set("theme", theme_tbl.clone()).ok()?;
    let val: Value = lua.load(source).eval().ok()?;
    let table = match val {
        Value::Table(t) => t,
        Value::Function(f) => f.call::<Table>(theme_tbl.clone()).ok()?,
        _ => return None,
    };
    let func: Function = table.get("render").ok()?;
    func.call::<String>((ctx_tbl, theme_tbl)).ok()
}

fn build_context_table(lua: &Lua, ctx: &Context) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("cwd", ctx.cwd.to_string_lossy().into_owned())?;
    t.set("user", ctx.user.as_str())?;
    t.set("exit_code", ctx.exit_code)?;
    t.set("duration_ms", ctx.duration_ms.unwrap_or(0))?;
    t.set("time", ctx.display_time())?;
    Ok(t)
}

fn build_theme_table(lua: &Lua, theme: &Theme) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("bg", hex(theme.background))?;
    t.set("fg", hex(theme.foreground))?;
    let ansi = lua.create_table()?;
    for (idx, color) in theme.ansi.iter().enumerate() {
        ansi.set(idx + 1, hex(*color))?;
    }
    t.set("ansi", ansi)?;
    Ok(t)
}

fn apply_root(cfg: &mut PromptConfig, t: &Table) {
    apply_flags(cfg, t);
    apply_styles(cfg, t);
    apply_directory(cfg, t);
    apply_git_symbols(cfg, t);
    apply_character(cfg, t);
    apply_languages(cfg, t);
    apply_extra(cfg, t);
}

fn apply_flags(cfg: &mut PromptConfig, t: &Table) {
    set_bool(t, "enabled", &mut cfg.enabled);
    set_str(t, "format", &mut cfg.format);
    set_bool(t, "add_newline", &mut cfg.add_newline);
    set_bool(t, "line_break", &mut cfg.line_break);
    set_str(t, "left_cap", &mut cfg.left_cap);
    set_str(t, "right_cap", &mut cfg.right_cap);
    set_str(t, "separator", &mut cfg.separator);
    set_bool(t, "username_show_always", &mut cfg.username_show_always);
    if let Ok(n) = t.get::<u64>("cmd_duration_min_ms") {
        cfg.cmd_duration_min_ms = n;
    }
}

fn apply_styles(cfg: &mut PromptConfig, t: &Table) {
    apply_sub_style(t, "username", &mut cfg.username);
    apply_sub_style(t, "username_root", &mut cfg.username_root);
    apply_sub_style(t, "git_branch", &mut cfg.git_branch);
    apply_sub_style(t, "git_status", &mut cfg.git_status);
    apply_sub_style(t, "cmd_duration", &mut cfg.cmd_duration);
    apply_sub_style(t, "status", &mut cfg.status);
    apply_sub_style(t, "time", &mut cfg.time);
}

fn apply_directory(cfg: &mut PromptConfig, root: &Table) {
    let Ok(t) = root.get::<Table>("directory") else {
        return;
    };
    apply_style_fields(&t, &mut cfg.directory.style);
    if let Ok(n) = t.get::<usize>("truncation_length") {
        cfg.directory.truncation_length = n;
    }
    set_str(
        &t,
        "truncation_symbol",
        &mut cfg.directory.truncation_symbol,
    );
    if let Ok(subs) = t.get::<Table>("substitutions") {
        for pair in subs.pairs::<String, String>().flatten() {
            cfg.directory.substitutions.insert(pair.0, pair.1);
        }
    }
}

fn apply_git_symbols(cfg: &mut PromptConfig, root: &Table) {
    let Ok(t) = root.get::<Table>("git_symbols") else {
        return;
    };
    let s: &mut GitStatusSymbols = &mut cfg.git_symbols;
    set_str(&t, "conflicted", &mut s.conflicted);
    set_str(&t, "ahead", &mut s.ahead);
    set_str(&t, "behind", &mut s.behind);
    set_str(&t, "diverged", &mut s.diverged);
    set_str(&t, "modified", &mut s.modified);
    set_str(&t, "untracked", &mut s.untracked);
    set_str(&t, "staged", &mut s.staged);
    set_str(&t, "deleted", &mut s.deleted);
    set_str(&t, "renamed", &mut s.renamed);
    set_str(&t, "stashed", &mut s.stashed);
}

fn apply_character(cfg: &mut PromptConfig, root: &Table) {
    let Ok(t) = root.get::<Table>("character") else {
        return;
    };
    set_bool(&t, "enabled", &mut cfg.character.enabled);
    set_str(&t, "success_symbol", &mut cfg.character.success_symbol);
    set_str(&t, "success_fg", &mut cfg.character.success_fg);
    set_str(&t, "error_symbol", &mut cfg.character.error_symbol);
    set_str(&t, "error_fg", &mut cfg.character.error_fg);
}

fn apply_languages(cfg: &mut PromptConfig, root: &Table) {
    let Ok(langs) = root.get::<Table>("languages") else {
        return;
    };
    for (name, lang) in &mut cfg.languages {
        let Ok(t) = langs.get::<Table>(name.as_str()) else {
            continue;
        };
        apply_style_fields(&t, &mut lang.style);
        set_bool(&t, "detect_version", &mut lang.detect_version);
    }
}

fn apply_extra(cfg: &mut PromptConfig, root: &Table) {
    let Ok(extra) = root.get::<Table>("extra_segments") else {
        return;
    };
    cfg.extra_segments = extra.sequence_values::<String>().flatten().collect();
}

fn apply_sub_style(root: &Table, key: &str, style: &mut ModuleStyle) {
    if let Ok(t) = root.get::<Table>(key) {
        apply_style_fields(&t, style);
    }
}

fn apply_style_fields(t: &Table, style: &mut ModuleStyle) {
    set_bool(t, "enabled", &mut style.enabled);
    set_str(t, "bg", &mut style.bg);
    set_str(t, "fg", &mut style.fg);
    set_bool(t, "bold", &mut style.bold);
    set_str(t, "symbol", &mut style.symbol);
}

fn set_str(t: &Table, key: &str, target: &mut String) {
    if let Ok(v) = t.get::<String>(key) {
        *target = v;
    }
}

fn set_bool(t: &Table, key: &str, target: &mut bool) {
    if let Ok(v) = t.get::<bool>(key) {
        *target = v;
    }
}

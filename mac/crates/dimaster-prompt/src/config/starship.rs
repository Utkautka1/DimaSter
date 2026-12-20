//! Фоллбэк-парсер существующего `ui/starship.toml` в `PromptConfig`.
//!
//! Нужен, чтобы пользователь без `ui/prompt.lua` сразу получил свой текущий
//! внешний вид и настройки (цвета, иконки, усечение пути, формат).

use super::{ModuleStyle, PromptConfig};

/// Применяет распознанные поля из текста `starship.toml` к `cfg`.
pub fn apply_toml(cfg: &mut PromptConfig, text: &str) {
    let Ok(doc) = text.parse::<toml::Table>() else {
        return;
    };
    if let Some(format) = doc.get("format").and_then(toml::Value::as_str) {
        cfg.format = format.to_owned();
    }
    if let Some(add_newline) = doc.get("add_newline").and_then(toml::Value::as_bool) {
        cfg.add_newline = add_newline;
    }
    apply_line_break(cfg, &doc);
    apply_username(cfg, &doc);
    apply_directory(cfg, &doc);
    apply_git(cfg, &doc);
    apply_time(cfg, &doc);
    apply_languages(cfg, &doc);
}

fn apply_line_break(cfg: &mut PromptConfig, doc: &toml::Table) {
    if let Some(disabled) = doc
        .get("line_break")
        .and_then(toml::Value::as_table)
        .and_then(|t| t.get("disabled"))
        .and_then(toml::Value::as_bool)
    {
        cfg.line_break = !disabled;
    }
}

fn apply_username(cfg: &mut PromptConfig, doc: &toml::Table) {
    let Some(t) = doc.get("username").and_then(toml::Value::as_table) else {
        return;
    };
    if let Some(v) = t.get("show_always").and_then(toml::Value::as_bool) {
        cfg.username_show_always = v;
    }
    apply_style_key(&mut cfg.username, t, "style_user");
    apply_style_key(&mut cfg.username_root, t, "style_root");
}

fn apply_directory(cfg: &mut PromptConfig, doc: &toml::Table) {
    let Some(t) = doc.get("directory").and_then(toml::Value::as_table) else {
        return;
    };
    apply_style_key(&mut cfg.directory.style, t, "style");
    if let Some(n) = t.get("truncation_length").and_then(toml::Value::as_integer)
        && let Ok(n) = usize::try_from(n)
    {
        cfg.directory.truncation_length = n;
    }
    if let Some(s) = t.get("truncation_symbol").and_then(toml::Value::as_str) {
        cfg.directory.truncation_symbol = s.to_owned();
    }
    if let Some(subs) = t.get("substitutions").and_then(toml::Value::as_table) {
        for (k, v) in subs {
            if let Some(val) = v.as_str() {
                cfg.directory
                    .substitutions
                    .insert(k.clone(), val.to_owned());
            }
        }
    }
}

fn apply_git(cfg: &mut PromptConfig, doc: &toml::Table) {
    if let Some(t) = doc.get("git_branch").and_then(toml::Value::as_table) {
        apply_style_key(&mut cfg.git_branch, t, "style");
        if let Some(sym) = t.get("symbol").and_then(toml::Value::as_str) {
            cfg.git_branch.symbol = sym.to_owned();
        }
    }
    if let Some(t) = doc.get("git_status").and_then(toml::Value::as_table) {
        apply_style_key(&mut cfg.git_status, t, "style");
    }
}

fn apply_time(cfg: &mut PromptConfig, doc: &toml::Table) {
    let Some(t) = doc.get("time").and_then(toml::Value::as_table) else {
        return;
    };
    if let Some(disabled) = t.get("disabled").and_then(toml::Value::as_bool) {
        cfg.time.enabled = !disabled;
    }
    apply_style_key(&mut cfg.time, t, "style");
}

fn apply_languages(cfg: &mut PromptConfig, doc: &toml::Table) {
    for (name, lang) in &mut cfg.languages {
        let Some(t) = doc.get(name).and_then(toml::Value::as_table) else {
            continue;
        };
        apply_style_key(&mut lang.style, t, "style");
        if let Some(sym) = t.get("symbol").and_then(toml::Value::as_str) {
            lang.style.symbol = sym.to_owned();
        }
        if let Some(disabled) = t.get("disabled").and_then(toml::Value::as_bool) {
            lang.style.enabled = !disabled;
        }
    }
}

/// Разбирает строку стиля Starship (`bg:#rrggbb fg:#rrggbb bold`).
fn apply_style_key(style: &mut ModuleStyle, table: &toml::Table, key: &str) {
    let Some(spec) = table.get(key).and_then(toml::Value::as_str) else {
        return;
    };
    for token in spec.split_whitespace() {
        if let Some(bg) = token.strip_prefix("bg:") {
            style.bg = bg.to_owned();
        } else if let Some(fg) = token.strip_prefix("fg:") {
            style.fg = fg.to_owned();
        } else if token == "bold" {
            style.bold = true;
        }
    }
}

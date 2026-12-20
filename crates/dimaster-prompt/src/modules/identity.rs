//! Базовые модули: пользователь, путь, длительность команды, статус, время, символ.

use std::path::Path;

use crate::config::{DirectoryConfig, PromptConfig};
use crate::context::Context;
use crate::render::{ansi, pill};

/// Рендерит имя пользователя (отдельный стиль для `root`).
pub fn render_username(cfg: &PromptConfig, ctx: &Context) -> String {
    let is_root = ctx.user == "root";
    if !is_root && !cfg.username_show_always {
        return String::new();
    }
    let style = if is_root {
        &cfg.username_root
    } else {
        &cfg.username
    };
    pill::render_pill(
        style,
        &ctx.user,
        &cfg.left_cap,
        &cfg.right_cap,
        &cfg.separator,
        ctx.shell,
    )
}

/// Рендерит сокращённый путь с учётом `home`, `substitutions` и `truncation_length`.
pub fn render_directory(cfg: &PromptConfig, ctx: &Context) -> String {
    let text = format_path(&ctx.cwd, ctx.home.as_deref(), &cfg.directory);
    pill::render_pill(
        &cfg.directory.style,
        &text,
        &cfg.left_cap,
        &cfg.right_cap,
        &cfg.separator,
        ctx.shell,
    )
}

/// Превращает абсолютный путь в компактный вид (`~/…/dir`).
pub fn format_path(cwd: &Path, home: Option<&Path>, dir: &DirectoryConfig) -> String {
    let raw = match home.and_then(|h| cwd.strip_prefix(h).ok()) {
        Some(rel) if rel.as_os_str().is_empty() => "~".to_owned(),
        Some(rel) => format!("~/{}", rel.to_string_lossy()),
        None => cwd.to_string_lossy().into_owned(),
    };
    truncate_parts(raw, dir)
}

fn truncate_parts(raw: String, dir: &DirectoryConfig) -> String {
    let mut parts: Vec<String> = raw
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| {
            dir.substitutions
                .get(s)
                .map_or(s, String::as_str)
                .to_owned()
        })
        .collect();
    if parts.is_empty() {
        return "/".to_owned();
    }
    if dir.truncation_length > 0 && parts.len() > dir.truncation_length {
        let tail = parts.split_off(parts.len() - dir.truncation_length);
        return format!("{}{}", dir.truncation_symbol, tail.join("/"));
    }
    if raw.starts_with('/') {
        format!("/{}", parts.join("/"))
    } else {
        parts.join("/")
    }
}

/// Рендерит длительность предыдущей команды, если она выше порога `cmd_duration_min_ms`.
pub fn render_duration(cfg: &PromptConfig, ctx: &Context) -> String {
    let Some(ms) = ctx.duration_ms else {
        return String::new();
    };
    if ms < cfg.cmd_duration_min_ms {
        return String::new();
    }
    let label = format_duration(ms);
    pill::render_pill(
        &cfg.cmd_duration,
        &label,
        &cfg.left_cap,
        &cfg.right_cap,
        &cfg.separator,
        ctx.shell,
    )
}

/// Форматирует миллисекунды в компактную строку (`2s`, `1m5s`, `350ms`).
pub fn format_duration(ms: u64) -> String {
    if ms < 1_000 {
        return format!("{ms}ms");
    }
    let secs = ms / 1_000;
    if secs < 60 {
        return format!("{secs}s");
    }
    let mins = secs / 60;
    let rem = secs % 60;
    format!("{mins}m{rem}s")
}

/// Рендерит ненулевой код завершения предыдущей команды.
pub fn render_exit_status(cfg: &PromptConfig, ctx: &Context) -> String {
    if ctx.exit_code == 0 {
        return String::new();
    }
    let label = ctx.exit_code.to_string();
    pill::render_pill(
        &cfg.status,
        &label,
        &cfg.left_cap,
        &cfg.right_cap,
        &cfg.separator,
        ctx.shell,
    )
}

/// Рендерит текущее время в формате `HH:MM`.
pub fn render_time(cfg: &PromptConfig, ctx: &Context) -> String {
    let label = ctx.display_time();
    pill::render_pill(
        &cfg.time,
        &label,
        &cfg.left_cap,
        &cfg.right_cap,
        &cfg.separator,
        ctx.shell,
    )
}

/// Рендерит финальный символ приглашения (`➜ `) с цветом по статусу.
pub fn render_character(cfg: &PromptConfig, ctx: &Context) -> String {
    if !cfg.character.enabled {
        return String::new();
    }
    let (sym, color) = if ctx.exit_code == 0 {
        (&cfg.character.success_symbol, &cfg.character.success_fg)
    } else {
        (&cfg.character.error_symbol, &cfg.character.error_fg)
    };
    format!(
        "{}{}{}{}",
        ansi::bold(ctx.shell),
        ansi::fg(color, ctx.shell),
        sym,
        ansi::reset(ctx.shell),
    )
}

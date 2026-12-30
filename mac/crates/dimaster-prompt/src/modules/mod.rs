//! Диспетчер модулей приглашения (`$username`, `$directory`, `$git_*`, языки, ...).

pub mod git;
pub mod identity;
pub mod languages;

use crate::config::PromptConfig;
use crate::context::Context;

/// Рендерит один модуль по имени из шаблона `format`.
pub fn render_module(name: &str, cfg: &PromptConfig, ctx: &Context) -> String {
    match name {
        "username" => identity::render_username(cfg, ctx),
        "directory" => identity::render_directory(cfg, ctx),
        "git_branch" => git::render_branch(cfg, ctx),
        "git_status" => git::render_status(cfg, ctx),
        "cmd_duration" => identity::render_duration(cfg, ctx),
        "status" => identity::render_exit_status(cfg, ctx),
        "time" => identity::render_time(cfg, ctx),
        "character" => identity::render_character(cfg, ctx),
        other => languages::render_language(other, cfg, ctx),
    }
}

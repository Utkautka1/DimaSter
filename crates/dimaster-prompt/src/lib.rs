//! Нативное приглашение командной строки DimaSter на чистом Rust.
//!
//! Заменяет внешний `starship`: читает `ui/prompt.lua` (с полной
//! кастомизацией и цветами активной темы) либо откатывается к
//! `ui/starship.toml`, формирует модули и умеет генерировать shell-init
//! скрипты для `zsh`, `bash` и `fish`.

#![forbid(unsafe_code)]

pub mod config;
pub mod context;
pub mod modules;
pub mod render;
pub mod shell;

pub use config::{
    CharacterConfig, DirectoryConfig, GitStatusSymbols, LanguageConfig, ModuleStyle, PromptConfig,
    load_config, load_config_from_dir,
};
pub use context::{Context, ShellKind};
pub use render::render_prompt;
pub use shell::init_script;

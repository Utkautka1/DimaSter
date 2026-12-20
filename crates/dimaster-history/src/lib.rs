//! Нативный аналог Atuin для DimaSter на чистом Rust + SQLite.
//!
//! Хранит историю команд с метаданными (`cwd`, `exit_code`, `duration_ms`,
//! `user@host`, `shell`, `session`, `output`), поддерживает импорт из
//! `~/.local/share/atuin/history.db` и `~/.zsh_history`, TUI-экраны
//! `Search`, `Inspect` (`Runs`/`Session`/`Stats`) и `Output`, а также
//! кастомизацию через `ui/history.lua`.

#![forbid(unsafe_code)]

pub mod config;
pub mod format;
pub mod shell;
pub mod store;
pub mod tui;

pub use config::{
    BoxChars, FilterMode, HistoryConfig, HistoryTexts, ListOrder, SearchMode, load_config,
    load_config_from_dir,
};
pub use shell::{ShellKind, init_script, init_script_with};
pub use store::{HistoryEntry, HistoryStats, NewEntry, Store, default_db_path};
pub use tui::{Selection, run_tui};

//! Хранение состояния: конфигурация, история, сессии и резервные копии.

pub(crate) mod backup;
pub(crate) mod config_files;
pub(crate) mod config_watch;
pub(crate) mod history_store;
pub(crate) mod restore;
pub(crate) mod settings;
pub(crate) mod shell_history;
pub(crate) mod store;
pub(crate) mod theme_export;

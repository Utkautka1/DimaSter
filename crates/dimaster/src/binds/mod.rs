//! Свои клавиши из меню «Изменение биндов».
//!
//! Они лежат обычным Lua-файлом в каталоге настроек (`editing.binds_file`),
//! читаются поверх остальных настроек и правятся и руками, и из меню.

mod assign;
mod chord;
mod file;

pub(crate) use assign::{rebind, reset};
pub(crate) use chord::{Pair, chords_of, label, mods_text};
pub(crate) use file::literal;

use std::path::PathBuf;

use dimaster_config::{Editing, config_dir};

/// Путь файла с клавишами для имени из `editing.binds_file`.
pub(crate) fn path(editing: &Editing) -> Option<PathBuf> {
    Some(config_dir()?.join(&editing.binds_file))
}

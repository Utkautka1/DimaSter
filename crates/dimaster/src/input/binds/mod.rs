//! Свои клавиши из меню «Изменение биндов».
//!
//! Они лежат обычным Lua-файлом в каталоге настроек (`editing.binds_file`),
//! читаются поверх остальных настроек и правятся и руками, и из меню.

mod assign;
mod chord;
mod file;

pub(crate) use assign::{rebind, reset};
pub(crate) use chord::{Pair, chord_spec, chords_of, label, mods_text};
pub(crate) use file::literal;

use std::path::PathBuf;

use dimaster_config::{Editing, config_dir};

/// Путь файла с клавишами для имени из `editing.binds_file`.
pub(crate) fn path(editing: &Editing) -> Option<PathBuf> {
    let dir = config_dir()?;
    if editing.binds_file == Editing::default().binds_file
        && let Some(found) =
            dimaster_config::resolve_config_file(&dir, "settings/binds.lua", "binds.lua")
    {
        return Some(found);
    }
    Some(dir.join(&editing.binds_file))
}

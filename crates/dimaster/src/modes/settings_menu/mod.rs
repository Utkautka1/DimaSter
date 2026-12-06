//! Правка настроек из палитры команд: список файлов с открытием в
//! редакторе, перепривязка клавиш и сообщения о применении настроек.

mod capture;
mod columns;
mod lists;
mod notices;
mod panel;

use dimaster_config::{Action, Editing};
use dimaster_i18n::tr;

/// Пункты палитры, которые принадлежат этому меню, с названиями из Lua.
pub(crate) fn palette_items(editing: &Editing) -> Vec<(String, Action)> {
    vec![
        (tr(editing.label("edit_config")), Action::EditConfig),
        (tr(editing.label("rebind_keys")), Action::RebindKeys),
    ]
}

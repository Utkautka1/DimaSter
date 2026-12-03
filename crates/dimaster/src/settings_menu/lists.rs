//! Два списка: файлы настроек и действия с их клавишами.

use dimaster_config::{Action, config_dir};
use dimaster_i18n::tr;

use crate::modes::palette;
use crate::modes::picker::{Kind, shell_escape};
use crate::view::View;
use crate::{binds, config_files};

use super::palette_items;

// команда редактора для файла: `{file}` или путь в конец
fn editor_command(editor: &str, path: &str) -> String {
    let file = shell_escape(path);
    match editor.contains("{file}") {
        true => editor.replace("{file}", &file),
        false => format!("{editor} {file}"),
    }
}

impl View {
    /// Все файлы настроек; Enter открывает выбранный в редакторе этой же сессии.
    pub(crate) fn open_config_files(&mut self) {
        let Some(root) = config_dir() else {
            return;
        };
        let editing = &self.config.editing;
        let found = config_files::list(&root, editing);
        let shown = |p: &std::path::Path| p.strip_prefix(&root).unwrap_or(p).display().to_string();
        let items = found.iter().map(|p| shown(p)).collect();
        let commands = found
            .iter()
            .map(|p| editor_command(&editing.editor, &p.to_string_lossy()))
            .collect();
        self.open_list(Kind::ConfigFiles, items, commands);
    }

    // действия, которым можно назначить клавиши, с названиями из палитры
    fn bindable(&self) -> Vec<(String, String, Action)> {
        let own = palette::builtin()
            .into_iter()
            .chain(palette_items(&self.config.editing));
        own.filter_map(|(title, action)| {
            let name = action.name()?;
            Some((title, name.to_owned(), action))
        })
        .collect()
    }

    /// Действия с их сочетаниями; Enter начинает перепривязку.
    pub(crate) fn open_binds(&mut self) {
        let editing = &self.config.editing;
        let mut items = Vec::new();
        let mut names = Vec::new();
        for (title, name, action) in self.bindable() {
            let keys = binds::chords_of(&self.config.keys, &action);
            let shown: Vec<String> = keys.iter().map(|(k, m)| binds::label(k, m)).collect();
            let keys = match shown.is_empty() {
                true => tr(editing.label("unbound")),
                false => shown.join(", "),
            };
            items.push(format!("{title}  —  {keys}"));
            names.push(name);
        }
        if editing.reset_item {
            items.push(tr(editing.label("reset_item")));
            names.push(String::new());
        }
        self.open_list(Kind::Binds, items, names);
    }

    /// Название действия для сообщений; без названия — само имя.
    pub(crate) fn action_title(&self, name: &str) -> String {
        let found = self.bindable().into_iter().find(|b| b.1 == name);
        found.map_or_else(|| name.to_owned(), |b| b.0)
    }
}

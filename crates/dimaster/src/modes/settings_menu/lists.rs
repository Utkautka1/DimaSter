//! Два списка: файлы настроек и действия с их клавишами.

use dimaster_config::{Action, config_dir};
use dimaster_i18n::tr;

use crate::app::view::View;
use crate::input::binds;
use crate::modes::launch::Command;
use crate::modes::palette;
use crate::modes::picker::{Kind, shell_escape};
use crate::storage::config_files;

use super::{columns, palette_items};

// команда редактора для файла: `{file}` или путь в конец
fn editor_command(editor: &str, path: &str) -> String {
    let file = shell_escape(path);
    match editor.contains("{file}") {
        true => editor.replace("{file}", &file),
        false => format!("{editor} {file}"),
    }
}

fn relative_label(
    path: &std::path::Path,
    root: &std::path::Path,
    dimash: Option<&std::path::Path>,
) -> String {
    if let Ok(rel) = path.strip_prefix(root) {
        return rel.display().to_string();
    }
    if let Some(rel) = dimash.and_then(|d| path.strip_prefix(d).ok()) {
        return format!("dimash/{}", rel.display());
    }
    path.display().to_string()
}

impl View {
    /// Все файлы настроек; Enter открывает выбранный в редакторе этой же сессии.
    pub(crate) fn open_config_files(&mut self) {
        let Some(root) = config_dir() else {
            return;
        };
        let editing = &self.config.editing;
        let found = config_files::list(&root, editing);
        let dimash_root = config_files::dimash_config_dir();
        let relative = |p: &std::path::Path| relative_label(p, &root, dimash_root.as_deref());
        let describe = |p: &std::path::Path| {
            let own = editing.description(&relative(p)).map(str::to_owned);
            own.unwrap_or_else(|| config_files::headline(p))
        };
        let rows: Vec<(String, String)> =
            found.iter().map(|p| (relative(p), describe(p))).collect();
        let commands = found
            .iter()
            .map(|p| {
                let path = p.to_string_lossy();
                format!("{path}\t{}", editor_command(&editing.editor, &path))
            })
            .collect();
        self.open_list(Kind::ConfigFiles, columns::aligned(&rows), commands);
    }

    // действия, которым можно назначить клавиши, с названиями из палитры
    fn bindable(&self) -> Vec<(String, String, Action)> {
        let own = palette::builtin()
            .into_iter()
            .chain(palette_items(&self.config.editing))
            .chain(std::iter::once((
                tr("Палитра команд"),
                Action::CommandPalette,
            )));
        own.filter_map(|(title, action)| {
            let name = action.name()?;
            Some((title, name.to_owned(), action))
        })
        .collect()
    }

    /// Действия с их сочетаниями; Enter начинает перепривязку.
    pub(crate) fn open_binds(&mut self) {
        let editing = &self.config.editing;
        let mut rows = Vec::new();
        let mut names = Vec::new();
        for (title, name, action) in self.bindable() {
            let keys = binds::chords_of(&self.config.keys, &action);
            let shown: Vec<String> = keys.iter().map(|(k, m)| binds::label(k, m)).collect();
            let keys = match shown.is_empty() {
                true => tr(editing.label("unbound")),
                false => shown.join(", "),
            };
            rows.push((title, keys));
            names.push(name);
        }
        let mut items = columns::aligned(&rows);
        if editing.reset_item {
            items.push(tr(editing.label("reset_item")));
            names.push(String::new());
        }
        self.open_list(Kind::Binds, items, names);
    }

    /// Копия файла в `backups/edits/`, затем редактор в этой же сессии.
    pub(crate) fn edit_file(&mut self, path: &str, command: Command) {
        let path = std::path::Path::new(path);
        let dimash_root = config_files::dimash_config_dir();
        let owned = |r: &std::path::Path| {
            path.starts_with(r) || dimash_root.as_ref().is_some_and(|d| path.starts_with(d))
        };
        if let Some(root) = config_dir().filter(|r| owned(r)) {
            let keep = self.config.editing.keep();
            if let Err(e) = crate::storage::backup::save(&root, path, keep) {
                log::warn!("{}: {e}", path.display());
            }
        }
        self.launch(command);
    }

    /// Название действия для сообщений; без названия — само имя.
    pub(crate) fn action_title(&self, name: &str) -> String {
        let found = self.bindable().into_iter().find(|b| b.1 == name);
        found.map_or_else(|| name.to_owned(), |b| b.0)
    }
}

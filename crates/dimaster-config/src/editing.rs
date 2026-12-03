//! Таблица `editing`: правка настроек из палитры команд — список файлов,
//! редактор, перепривязка клавиш и перезагрузка при сохранении.

use mlua::Table;

use crate::ConfigError;

/// Имя надписи и её текст.
pub type Labels = Vec<(String, String)>;

#[derive(Debug, Clone, PartialEq)]
pub struct Editing {
    /// Команда редактора; `{file}` — место пути, без него путь идёт в конец.
    pub editor: String,
    /// Расширения файлов в списке.
    pub extensions: Vec<String>,
    /// Папки списка и слежения сверх каталога настроек.
    pub extra_dirs: Vec<String>,
    /// Имена папок, которые список не заходит.
    pub skip: Vec<String>,
    /// Глубина обхода папок.
    pub depth: usize,
    /// Файл со своими клавишами внутри каталога настроек.
    pub binds_file: String,
    /// Клавиша отмены и клавиша «снять сочетание» при перепривязке.
    pub cancel_key: String,
    pub clear_key: String,
    /// Пункт «сбросить все свои клавиши» в списке.
    pub reset_item: bool,
    /// Сколько показывать плашки, мс.
    pub notice_ms: u64,
    /// Сообщать о применении и ошибках после сохранения.
    pub reload_notice: bool,
    /// Пауза после последнего изменения файла перед перечитыванием, мс.
    pub reload_delay_ms: u64,
    /// Файлы с такими окончаниями перезагрузку не вызывают.
    pub ignore: Vec<String>,
    pub labels: Labels,
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| (*w).to_owned()).collect()
}

// порядок строк тот же, что после чтения настроек
fn labels() -> Labels {
    let list = [
        ("binds_header", " Клавиши: {q}_  (Enter изменить)"),
        ("bound", "{key} → {action}"),
        ("cancelled", "Отменено"),
        (
            "capture",
            "«{action}»: нажмите новое сочетание  (Esc отмена · Backspace снять)",
        ),
        ("cleared", "Сочетание снято: {action}"),
        ("edit_config", "Настройки: изменить конфиг"),
        (
            "files_header",
            " Конфиги: {q}_  (Enter открыть в редакторе)",
        ),
        ("rebind_keys", "Настройки: изменение биндов"),
        ("reload_error", "Ошибка в настройках: {error}"),
        ("reloaded", "Настройки применены"),
        ("reset", "Свои клавиши сброшены"),
        ("reset_item", "Сбросить все свои клавиши"),
        ("unbound", "не назначено"),
    ];
    list.map(|(name, text)| (name.to_owned(), text.to_owned()))
        .to_vec()
}

impl Default for Editing {
    fn default() -> Self {
        Self {
            editor: "nano".to_owned(),
            extensions: words(&["lua"]),
            extra_dirs: Vec::new(),
            skip: words(&["backups"]),
            depth: 4,
            binds_file: "binds.lua".to_owned(),
            cancel_key: "escape".to_owned(),
            clear_key: "backspace".to_owned(),
            reset_item: true,
            notice_ms: 2500,
            reload_notice: true,
            reload_delay_ms: 150,
            ignore: words(&[".bak", "~", ".swp", ".swx", ".tmp"]),
            labels: labels(),
        }
    }
}

impl Editing {
    /// Надпись по имени; незнакомое имя возвращается как есть.
    pub fn label<'a>(&'a self, name: &'a str) -> &'a str {
        let found = self.labels.iter().find(|l| l.0 == name);
        found.map_or(name, |l| l.1.as_str())
    }
}

fn flag<T: mlua::FromLua>(found: &Table, key: &str, target: &mut T) -> Result<(), ConfigError> {
    if let Some(value) = found.get::<Option<T>>(key)? {
        *target = value;
    }
    Ok(())
}

// имя файла не выходит из каталога настроек
fn file_name(found: &Table, target: &mut String) -> Result<(), ConfigError> {
    flag(found, "binds_file", target)?;
    let bad = target.is_empty() || target.contains(['/', '\\']) || target.starts_with('.');
    match bad {
        true => Err(ConfigError::new("editing.binds_file", target)),
        false => Ok(()),
    }
}

// управляющие знаки в надписях командовали бы терминалом
fn texts(found: &Table, editing: &mut Editing) -> Result<(), ConfigError> {
    let Some(labels) = found.get::<Option<Table>>("labels")? else {
        return Ok(());
    };
    for pair in labels.pairs::<String, String>() {
        let (name, value) = pair?;
        if value.chars().any(char::is_control) {
            return Err(ConfigError::new("editing.labels", &name));
        }
        match editing.labels.iter_mut().find(|l| l.0 == name) {
            Some(entry) => entry.1 = value,
            None => editing.labels.push((name, value)),
        }
    }
    Ok(())
}

pub(crate) fn apply(found: &Table, editing: &mut Editing) -> Result<(), ConfigError> {
    flag(found, "editor", &mut editing.editor)?;
    flag(found, "extensions", &mut editing.extensions)?;
    flag(found, "extra_dirs", &mut editing.extra_dirs)?;
    flag(found, "skip", &mut editing.skip)?;
    flag(found, "depth", &mut editing.depth)?;
    editing.depth = editing.depth.clamp(1, 12);
    file_name(found, &mut editing.binds_file)?;
    flag(found, "cancel_key", &mut editing.cancel_key)?;
    flag(found, "clear_key", &mut editing.clear_key)?;
    flag(found, "reset_item", &mut editing.reset_item)?;
    flag(found, "notice_ms", &mut editing.notice_ms)?;
    flag(found, "reload_notice", &mut editing.reload_notice)?;
    flag(found, "reload_delay_ms", &mut editing.reload_delay_ms)?;
    editing.reload_delay_ms = editing.reload_delay_ms.clamp(0, 5000);
    flag(found, "ignore", &mut editing.ignore)?;
    texts(found, editing)
}

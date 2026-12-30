//! Таблица `project`: откуда брать команды проекта для их списка.

mod defaults;

use mlua::Table;

use crate::ConfigError;

/// Настройки обнаружения команд проекта для таблицы `project`.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    /// Включено ли обнаружение команд проекта.
    pub enabled: bool,
    /// Рецепты `justfile`.
    pub just: bool,
    /// Цели `Makefile`.
    pub make: bool,
    /// Чем запускать сценарии `package.json`: `"auto"` — по lock-файлу (npm, yarn,
    /// pnpm, bun), пустая строка — не читать.
    pub npm: String,
    /// Чем запускать задачи `Taskfile.yml`.
    pub task_run: String,
    /// Какие разборщики работают и в каком порядке: `just`, `make`, `node`, `cargo`,
    /// `go`, `task`, `python`, `compose`, `ruby`, `dart`, `matlab`, `markers`, `loose`.
    pub parsers: Vec<String>,
    /// Файл-признак в папке и команды, которые он добавляет.
    pub files: Vec<(String, Vec<String>)>,
    /// Отдельные файлы без проекта (`*.sh`): команды только в папке без проекта.
    pub loose: Vec<(String, Vec<String>)>,
    /// Сколько файлов по шаблону из `loose` получают команды.
    pub loose_max: usize,
    /// Не показывать команды программ, которых нет в системе.
    pub hide_missing: bool,
    /// Пока на переднем плане одна из этих программ, локальные команды не предлагаются.
    pub remote_programs: Vec<String>,
    /// Имена файлов рецептов `just`.
    pub just_files: Vec<String>,
    /// Команда запуска рецептов `just`.
    pub just_run: String,
    /// Имена файлов целей `make`.
    pub make_files: Vec<String>,
    /// Команда запуска целей `make`.
    pub make_run: String,
    /// Файлы крупнее не читаются.
    pub max_kb: u64,
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|n| (*n).to_owned()).collect()
}

impl Default for Project {
    fn default() -> Self {
        Self {
            enabled: true,
            just: true,
            make: true,
            npm: "auto".to_owned(),
            task_run: "task".to_owned(),
            parsers: names(&[
                "just", "make", "node", "cargo", "go", "task", "python", "compose", "ruby", "dart",
                "matlab", "markers", "loose",
            ]),
            just_files: names(&["justfile", "Justfile", ".justfile"]),
            just_run: "just".to_owned(),
            make_files: names(&["GNUmakefile", "makefile", "Makefile"]),
            make_run: "make".to_owned(),
            max_kb: 1024,
            files: known_files(),
            loose: loose_files(),
            loose_max: 100,
            hide_missing: true,
            remote_programs: names(&["ssh", "mosh-client", "telnet", "et"]),
        }
    }
}

fn entry(file: &str, commands: &[&str]) -> (String, Vec<String>) {
    (file.to_owned(), names(commands))
}

// отдельные файлы без проекта
fn loose_files() -> Vec<(String, Vec<String>)> {
    let table = defaults::LOOSE;
    let mut found: Vec<_> = table
        .iter()
        .map(|(file, commands)| entry(file, commands))
        .collect();
    found.sort();
    found
}

// файлы-признаки по языкам; свои из `project.files` их дополняют и заменяют
fn known_files() -> Vec<(String, Vec<String>)> {
    let table = defaults::TABLE;
    let mut found: Vec<_> = table
        .iter()
        .map(|(file, commands)| entry(file, commands))
        .collect();
    // порядок как после чтения настроек: таблица Lua не хранит порядок
    found.sort();
    found
}

// своё из `files` и `loose` дополняет и заменяет встроенное по ключу
fn merge(table: &Table, key: &str, target: &mut Vec<(String, Vec<String>)>) -> mlua::Result<()> {
    let Some(found) = table.get::<Option<Table>>(key)? else {
        return Ok(());
    };
    for pair in found.pairs::<String, Vec<String>>() {
        let (file, commands) = pair?;
        target.retain(|f| f.0 != file);
        target.push((file, commands));
    }
    // порядок таблицы Lua случаен
    target.sort();
    Ok(())
}

fn set<T: mlua::FromLua>(table: &Table, key: &str, target: &mut T) -> mlua::Result<()> {
    if let Some(value) = table.get::<Option<T>>(key)? {
        *target = value;
    }
    Ok(())
}

fn sources(table: &Table, project: &mut Project) -> mlua::Result<()> {
    set(table, "just_files", &mut project.just_files)?;
    set(table, "just_run", &mut project.just_run)?;
    set(table, "make_files", &mut project.make_files)?;
    set(table, "make_run", &mut project.make_run)?;
    set(table, "max_kb", &mut project.max_kb)
}

pub(crate) fn apply(table: &Table, project: &mut Project) -> Result<(), ConfigError> {
    set(table, "enabled", &mut project.enabled)?;
    project.just = table.get::<Option<bool>>("just")?.unwrap_or(project.just);
    project.make = table.get::<Option<bool>>("make")?.unwrap_or(project.make);
    if let Some(npm) = table.get::<Option<String>>("npm")? {
        project.npm = npm;
    }
    sources(table, project)?;
    set(table, "task_run", &mut project.task_run)?;
    set(table, "parsers", &mut project.parsers)?;
    set(table, "loose_max", &mut project.loose_max)?;
    set(table, "hide_missing", &mut project.hide_missing)?;
    set(table, "remote_programs", &mut project.remote_programs)?;
    merge(table, "loose", &mut project.loose)?;
    Ok(merge(table, "files", &mut project.files)?)
}

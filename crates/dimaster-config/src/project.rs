//! Таблица `project`: откуда брать команды проекта для их списка.

use mlua::Table;

use crate::ConfigError;

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    /// Рецепты `justfile`.
    pub just: bool,
    /// Цели `Makefile`.
    pub make: bool,
    /// Чем запускать сценарии `package.json`; пустая строка — не читать.
    pub npm: String,
    /// Файл-признак в папке и команды, которые он добавляет.
    pub files: Vec<(String, Vec<String>)>,
    /// Имена файлов рецептов и целей и чем их запускать.
    pub just_files: Vec<String>,
    pub just_run: String,
    pub make_files: Vec<String>,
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
            just: true,
            make: true,
            npm: "npm run".to_owned(),
            just_files: names(&["justfile", "Justfile", ".justfile"]),
            just_run: "just".to_owned(),
            make_files: names(&["GNUmakefile", "makefile", "Makefile"]),
            make_run: "make".to_owned(),
            max_kb: 1024,
            files: known_files(),
        }
    }
}

fn entry(file: &str, commands: &[&str]) -> (String, Vec<String>) {
    (file.to_owned(), names(commands))
}

// файл-признак и его команды
fn known_files() -> Vec<(String, Vec<String>)> {
    vec![
        entry("Cargo.toml", &["cargo build", "cargo test", "cargo run"]),
        entry(
            "docker-compose.yml",
            &["docker compose up -d", "docker compose down"],
        ),
        entry(
            "go.mod",
            &[
                "go build ./...",
                "go test ./...",
                "go run .",
                "go vet ./...",
                "go fmt ./...",
                "go mod tidy",
            ],
        ),
    ]
}

fn files(table: &Table, project: &mut Project) -> mlua::Result<()> {
    let Some(found) = table.get::<Option<Table>>("files")? else {
        return Ok(());
    };
    for pair in found.pairs::<String, Vec<String>>() {
        let (file, commands) = pair?;
        project.files.retain(|f| f.0 != file);
        project.files.push((file, commands));
    }
    // порядок таблицы Lua случаен
    project.files.sort();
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
    project.just = table.get::<Option<bool>>("just")?.unwrap_or(project.just);
    project.make = table.get::<Option<bool>>("make")?.unwrap_or(project.make);
    if let Some(npm) = table.get::<Option<String>>("npm")? {
        project.npm = npm;
    }
    sources(table, project)?;
    Ok(files(table, project)?)
}

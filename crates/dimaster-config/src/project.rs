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
}

impl Default for Project {
    fn default() -> Self {
        let entry = |file: &str, commands: &[&str]| {
            let commands = commands.iter().map(|c| (*c).to_owned()).collect();
            (file.to_owned(), commands)
        };
        Self {
            just: true,
            make: true,
            npm: "npm run".to_owned(),
            files: vec![
                entry("Cargo.toml", &["cargo build", "cargo test", "cargo run"]),
                entry(
                    "docker-compose.yml",
                    &["docker compose up -d", "docker compose down"],
                ),
                entry("go.mod", &["go build ./...", "go test ./..."]),
            ],
        }
    }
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

pub(crate) fn apply(table: &Table, project: &mut Project) -> Result<(), ConfigError> {
    project.just = table.get::<Option<bool>>("just")?.unwrap_or(project.just);
    project.make = table.get::<Option<bool>>("make")?.unwrap_or(project.make);
    if let Some(npm) = table.get::<Option<String>>("npm")? {
        project.npm = npm;
    }
    Ok(files(table, project)?)
}

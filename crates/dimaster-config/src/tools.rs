//! Таблица `tools`: команды корзины, архивов, дисков и процессов.

use mlua::Table;

use crate::ConfigError;

/// Окончание имени архива и команда; `{file}`, `{dir}` подставляются.
pub type Archivers = Vec<(String, Vec<String>)>;

#[derive(Debug, Clone, PartialEq)]
pub struct Tools {
    /// Имя команды корзины; пустое — не заводить.
    pub trash: String,
    pub unpack: String,
    pub pack: String,
    pub unpackers: Archivers,
    /// Здесь вместо `{files}` идут упаковываемые пути.
    pub packers: Archivers,
    /// Имена команд: диски, размеры папок, процессы; пустое — не заводить.
    pub disks: String,
    pub usage: String,
    pub processes: String,
    /// Сколько строк показывать в размерах и процессах.
    pub rows: usize,
    /// Ширина полосы заполнения в знаках.
    pub bar_width: usize,
    /// Типы файловых систем, которые не считаются дисками.
    pub skipped_filesystems: Vec<String>,
}

fn table(entries: &[(&str, &str)]) -> Archivers {
    let words = |line: &str| line.split_whitespace().map(str::to_owned).collect();
    let mut found: Archivers = entries
        .iter()
        .map(|e| (e.0.to_owned(), words(e.1)))
        .collect();
    // тот же порядок, что и после чтения настроек: порядок таблицы Lua случаен
    found.sort();
    found
}

fn unpackers() -> Archivers {
    let tar = "tar -xf {file} -C {dir}";
    let seven = "7z x {file} -o{dir}";
    table(&[
        (".tar", tar),
        (".tar.gz", tar),
        (".tgz", tar),
        (".tar.xz", tar),
        (".tar.bz2", tar),
        (".tar.zst", tar),
        (".zip", "unzip -q {file} -d {dir}"),
        (".7z", seven),
        (".rar", seven),
    ])
}

fn packers() -> Archivers {
    table(&[
        (".tar", "tar -cf {file} -- {files}"),
        (".tar.gz", "tar -czf {file} -- {files}"),
        (".tar.xz", "tar -cJf {file} -- {files}"),
        (".tar.zst", "tar --zstd -cf {file} -- {files}"),
        (".zip", "zip -qr {file} {files}"),
        (".7z", "7z a {file} {files}"),
    ])
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            trash: "del".to_owned(),
            unpack: "unpack".to_owned(),
            pack: "pack".to_owned(),
            unpackers: unpackers(),
            packers: packers(),
            disks: "disks".to_owned(),
            usage: "usage".to_owned(),
            processes: "processes".to_owned(),
            rows: 15,
            bar_width: 20,
            skipped_filesystems: vec!["squashfs".to_owned()],
        }
    }
}

// имя становится именем функции shell
fn name(found: &Table, key: &str, target: &mut String) -> Result<(), ConfigError> {
    let Some(text) = found.get::<Option<String>>(key)? else {
        return Ok(());
    };
    let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    if text.starts_with('-') || !text.chars().all(safe) {
        return Err(ConfigError::new(key, &text));
    }
    *target = text;
    Ok(())
}

fn archivers(found: &Table, key: &str, target: &mut Archivers) -> Result<(), ConfigError> {
    let Some(entries) = found.get::<Option<Table>>(key)? else {
        return Ok(());
    };
    for pair in entries.pairs::<String, Vec<String>>() {
        let (ending, command) = pair?;
        target.retain(|t| t.0 != ending);
        target.push((ending, command));
    }
    target.sort();
    Ok(())
}

// списки: сколько и что показывать
fn listings(found: &Table, tools: &mut Tools) -> Result<(), ConfigError> {
    name(found, "disks", &mut tools.disks)?;
    name(found, "usage", &mut tools.usage)?;
    name(found, "processes", &mut tools.processes)?;
    let rows = found.get::<Option<usize>>("rows")?.unwrap_or(tools.rows);
    // опечатка не должна выделить гигабайты под полосу
    let width = found
        .get::<Option<usize>>("bar_width")?
        .unwrap_or(tools.bar_width);
    (tools.rows, tools.bar_width) = (rows, width.min(200));
    if let Some(kinds) = found.get::<Option<Vec<String>>>("skipped_filesystems")? {
        tools.skipped_filesystems = kinds;
    }
    Ok(())
}

pub(crate) fn apply(found: &Table, tools: &mut Tools) -> Result<(), ConfigError> {
    listings(found, tools)?;
    name(found, "trash", &mut tools.trash)?;
    name(found, "unpack", &mut tools.unpack)?;
    name(found, "pack", &mut tools.pack)?;
    archivers(found, "unpackers", &mut tools.unpackers)?;
    archivers(found, "packers", &mut tools.packers)
}

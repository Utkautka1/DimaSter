//! Таблица `tools`: команды корзины, архивов, дисков и процессов.

use mlua::Table;

use crate::ConfigError;

/// Окончание имени архива и команда; `{file}`, `{dir}` подставляются.
pub type Archivers = Vec<(String, Vec<String>)>;

/// Настройки встроенных CLI-утилит из таблицы `tools`.
#[derive(Debug, Clone, PartialEq)]
pub struct Tools {
    /// Включены ли встроенные CLI-утилиты (`tools`).
    pub enabled: bool,
    /// Имя команды корзины; пустое — не заводить.
    pub trash: String,
    /// Имя команды распаковки архивов; пустое — не заводить.
    pub unpack: String,
    /// Имя команды упаковки архивов; пустое — не заводить.
    pub pack: String,
    /// Сопоставление расширений и команд распаковки.
    pub unpackers: Archivers,
    /// Здесь вместо `{files}` идут упаковываемые пути.
    pub packers: Archivers,
    /// Имя команды списка дисков; пустое — не заводить.
    pub disks: String,
    /// Имя команды размеров папок; пустое — не заводить.
    pub usage: String,
    /// Имя команды списка процессов; пустое — не заводить.
    pub processes: String,
    /// Сколько строк показывать в размерах и процессах.
    pub rows: usize,
    /// Ширина полосы заполнения в знаках.
    pub bar_width: usize,
    /// Типы файловых систем, которые не считаются дисками.
    pub skipped_filesystems: Vec<String>,
    /// Символ заполненной части полосы прогресса.
    pub bar_full: String,
    /// Символ пустой части полосы прогресса.
    pub bar_empty: String,
    /// Своя корзина; пустое — общая `~/.local/share/Trash`.
    pub trash_dir: String,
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
            enabled: true,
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
            bar_full: "█".to_owned(),
            bar_empty: "░".to_owned(),
            trash_dir: String::new(),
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
    (tools.rows, tools.bar_width) = (rows, width.min(dimaster_limits::BAR_WIDTH_MAX.size()));
    if let Some(kinds) = found.get::<Option<Vec<String>>>("skipped_filesystems")? {
        tools.skipped_filesystems = kinds;
    }
    Ok(())
}

// знаки уходят в вывод терминала: управляющие запрещены
fn text(found: &Table, key: &str, target: &mut String) -> Result<(), ConfigError> {
    if let Some(value) = found.get::<Option<String>>(key)? {
        if value.chars().any(char::is_control) {
            return Err(ConfigError::new(key, &value));
        }
        *target = value;
    }
    Ok(())
}

pub(crate) fn apply(found: &Table, tools: &mut Tools) -> Result<(), ConfigError> {
    if let Some(enabled) = found.get::<Option<bool>>("enabled")? {
        tools.enabled = enabled;
    }
    listings(found, tools)?;
    text(found, "bar_full", &mut tools.bar_full)?;
    text(found, "bar_empty", &mut tools.bar_empty)?;
    text(found, "trash_dir", &mut tools.trash_dir)?;
    name(found, "trash", &mut tools.trash)?;
    name(found, "unpack", &mut tools.unpack)?;
    name(found, "pack", &mut tools.pack)?;
    archivers(found, "unpackers", &mut tools.unpackers)?;
    archivers(found, "packers", &mut tools.packers)
}

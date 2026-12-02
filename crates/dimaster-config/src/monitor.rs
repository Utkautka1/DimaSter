//! Таблица `monitor`: экран процессов `dimaster top`.

use mlua::Table;

use crate::ConfigError;

/// Имя действия или оформления и его значения.
pub type Named<T> = Vec<(String, T)>;

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    /// Имя команды shell; пустое — не заводить.
    pub command: String,
    pub interval_ms: u64,
    /// Панели сверху вниз.
    pub panels: Vec<String>,
    pub columns: Vec<String>,
    /// Колонка сортировки.
    pub sort: String,
    pub tree: bool,
    /// Спрашивать перед отправкой сигнала.
    pub confirm: bool,
    /// Сколько ядер в одной строке; 0 — по ширине окна.
    pub cpu_columns: usize,
    pub bar_full: String,
    pub bar_empty: String,
    /// Знак ветки дерева.
    pub branch: String,
    pub keys: Named<Vec<String>>,
    /// Параметры SGR для частей экрана.
    pub colors: Named<String>,
}

fn words(list: &str) -> Vec<String> {
    list.split_whitespace().map(str::to_owned).collect()
}

// порядок строк тот же, что после чтения настроек
fn keys() -> Named<Vec<String>> {
    let list = [
        ("bottom", "end G"),
        ("down", "down j"),
        ("help", "? f1"),
        ("kill", "x f9"),
        ("kill_hard", "X"),
        ("page_down", "pagedown ctrl+d"),
        ("page_up", "pageup ctrl+u"),
        ("pause", "space p"),
        ("quit", "q f10 ctrl+c"),
        ("reverse", "r"),
        ("search", "/ f3"),
        ("sort", "s f6"),
        ("top", "home g"),
        ("tree", "t f5"),
        ("user", "u"),
    ];
    list.map(|(name, keys)| (name.to_owned(), words(keys)))
        .to_vec()
}

fn colors() -> Named<String> {
    let list = [
        ("bar_high", "31"),
        ("bar_low", "32"),
        ("bar_middle", "33"),
        ("header", "7"),
        ("label", "1;36"),
        ("message", "1;33"),
        ("muted", "2"),
        ("selected", "30;46"),
    ];
    list.map(|(name, code)| (name.to_owned(), code.to_owned()))
        .to_vec()
}

impl Default for Monitor {
    fn default() -> Self {
        Self {
            command: "mon".to_owned(),
            interval_ms: 1500,
            panels: words("cpu memory system network disks"),
            columns: words("pid user nice threads memory state cpu mem time command"),
            sort: "cpu".to_owned(),
            tree: false,
            confirm: true,
            cpu_columns: 0,
            bar_full: "|".to_owned(),
            bar_empty: " ".to_owned(),
            branch: "└ ".to_owned(),
            keys: keys(),
            colors: colors(),
        }
    }
}

// управляющие символы командовали бы терминалом
fn text(found: &Table, key: &str, target: &mut String) -> Result<(), ConfigError> {
    if let Some(value) = found.get::<Option<String>>(key)? {
        if value.chars().any(char::is_control) {
            return Err(ConfigError::new(key, &value));
        }
        *target = value;
    }
    Ok(())
}

fn flag<T: mlua::FromLua>(found: &Table, key: &str, target: &mut T) -> Result<(), ConfigError> {
    if let Some(value) = found.get::<Option<T>>(key)? {
        *target = value;
    }
    Ok(())
}

fn replace<T: Clone>(list: &mut Named<T>, name: String, value: T) {
    match list.iter_mut().find(|e| e.0 == name) {
        Some(entry) => entry.1 = value,
        None => list.push((name, value)),
    }
}

fn tables(found: &Table, monitor: &mut Monitor) -> Result<(), ConfigError> {
    if let Some(keys) = found.get::<Option<Table>>("keys")? {
        for pair in keys.pairs::<String, Vec<String>>() {
            let (name, value) = pair?;
            replace(&mut monitor.keys, name, value);
        }
    }
    if let Some(colors) = found.get::<Option<Table>>("colors")? {
        for pair in colors.pairs::<String, String>() {
            let (name, code) = pair?;
            if !code.chars().all(|c| c.is_ascii_digit() || c == ';') {
                return Err(ConfigError::new("monitor.colors", &code));
            }
            replace(&mut monitor.colors, name, code);
        }
    }
    Ok(())
}

// имя становится именем функции shell
fn command(found: &Table, target: &mut String) -> Result<(), ConfigError> {
    text(found, "command", target)?;
    let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    match target.starts_with('-') || !target.chars().all(safe) {
        true => Err(ConfigError::new("monitor.command", target)),
        false => Ok(()),
    }
}

pub(crate) fn apply(found: &Table, monitor: &mut Monitor) -> Result<(), ConfigError> {
    command(found, &mut monitor.command)?;
    flag(found, "interval_ms", &mut monitor.interval_ms)?;
    // слишком частый опрос сам занял бы процессор
    monitor.interval_ms = monitor.interval_ms.clamp(250, 60_000);
    flag(found, "panels", &mut monitor.panels)?;
    flag(found, "columns", &mut monitor.columns)?;
    flag(found, "sort", &mut monitor.sort)?;
    flag(found, "tree", &mut monitor.tree)?;
    flag(found, "confirm", &mut monitor.confirm)?;
    flag(found, "cpu_columns", &mut monitor.cpu_columns)?;
    text(found, "bar_full", &mut monitor.bar_full)?;
    text(found, "bar_empty", &mut monitor.bar_empty)?;
    text(found, "branch", &mut monitor.branch)?;
    tables(found, monitor)
}

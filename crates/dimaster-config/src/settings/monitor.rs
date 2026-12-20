//! Таблица `monitor`: экран процессов `dimaster top`.

use mlua::Table;

use crate::ConfigError;

/// Имя действия или оформления и его значения.
pub type Named<T> = Vec<(String, T)>;

/// Настройки монитора процессов `dimaster top`.
#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    /// Включён ли монитор процессов `dimaster top`.
    pub enabled: bool,
    /// Имя команды shell; пустое — не заводить.
    pub command: String,
    /// Интервал обновления данных в миллисекундах.
    pub interval_ms: u64,
    /// Панели сверху вниз.
    pub panels: Vec<String>,
    /// Отображаемые колонки таблицы процессов.
    pub columns: Vec<String>,
    /// Колонка сортировки.
    pub sort: String,
    /// Включать обратный порядок сортировки по умолчанию.
    pub reverse: bool,
    /// Показывать только процессы текущего пользователя по умолчанию.
    pub own_only: bool,
    /// Показывать процессы деревом по умолчанию.
    pub tree: bool,
    /// Показывать потоки.
    pub threads: bool,
    /// Сигналы меню по порядку, без `SIG`.
    pub signals: Vec<String>,
    /// Спрашивать перед отправкой сигнала.
    pub confirm: bool,
    /// Клавиши подтверждения отправки сигнала.
    pub confirm_keys: Vec<String>,
    /// Варианты интервала обновления в меню настроек (мс).
    pub interval_steps: Vec<u64>,
    /// Сколько ядер в одной строке; 0 — по ширине окна.
    pub cpu_columns: usize,
    /// Символ заполненной части полосы загрузки.
    pub bar_full: String,
    /// Символ пустой части полосы загрузки.
    pub bar_empty: String,
    /// Знак ветки дерева.
    pub branch: String,
    /// Назначения клавиш по именам действий.
    pub keys: Named<Vec<String>>,
    /// Параметры SGR для частей экрана.
    pub colors: Named<String>,
    /// Все надписи и знаки: панели, заголовки колонок, стрелки, подсказка.
    pub labels: Named<String>,
    /// Ширины колонок и пороги.
    pub sizes: Named<u64>,
    /// Колонки, по которым по очереди идёт сортировка.
    pub sorts: Vec<String>,
}

fn words(list: &str) -> Vec<String> {
    list.split_whitespace().map(str::to_owned).collect()
}

fn movement() -> [(&'static str, &'static str); 6] {
    [
        ("bottom", "end G"),
        ("down", "down j"),
        ("page_down", "pagedown ctrl+d"),
        ("page_up", "pageup ctrl+u"),
        ("top", "home g"),
        ("up", "up k"),
    ]
}

fn commands() -> [(&'static str, &'static str); 20] {
    [
        ("details", "enter l"),
        ("filter", "f f4"),
        ("help", "? h f1"),
        ("kill", "x d"),
        ("kill_hard", "X D"),
        ("nice_down", "- [ f7"),
        ("nice_up", "+ ] f8"),
        ("pause", "space p"),
        ("quit", "q f10 ctrl+c"),
        ("reverse", "r"),
        ("search", "/ f3"),
        ("setup", "S f2"),
        ("signals", "K f9"),
        ("sort", "s"),
        ("sort_menu", "o f6"),
        ("tag", "m"),
        ("threads", "H"),
        ("tree", "t f5"),
        ("untag", "U"),
        ("user", "u"),
    ]
}

fn keys() -> Named<Vec<String>> {
    let list = movement().into_iter().chain(commands());
    let mut found: Named<Vec<String>> = list
        .map(|(name, keys)| (name.to_owned(), words(keys)))
        .collect();
    found.sort();
    found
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
        ("tagged", "1;33"),
    ];
    list.map(|(name, code)| (name.to_owned(), code.to_owned()))
        .to_vec()
}

impl Default for Monitor {
    fn default() -> Self {
        Self {
            enabled: true,
            command: "mon".to_owned(),
            interval_ms: 1500,
            panels: words("cpu memory system network disks"),
            columns: words("pid user nice threads memory state cpu mem time command"),
            sort: "cpu".to_owned(),
            reverse: false,
            own_only: false,
            tree: false,
            threads: false,
            signals: words("TERM KILL INT HUP QUIT STOP CONT USR1 USR2"),
            confirm: true,
            confirm_keys: words("y Y н Н enter"),
            interval_steps: vec![500, 1000, 1500, 2000],
            cpu_columns: 0,
            bar_full: "|".to_owned(),
            bar_empty: " ".to_owned(),
            branch: "└ ".to_owned(),
            keys: keys(),
            colors: colors(),
            labels: labels(),
            sizes: sizes(),
            sorts: words("cpu memory time pid user threads nice command"),
        }
    }
}

// заголовки колонок
fn headers() -> [(&'static str, &'static str); 10] {
    [
        ("command", "Command"),
        ("cpu", "CPU%"),
        ("mem", "MEM%"),
        ("memory", "RES"),
        ("nice", "NI"),
        ("pid", "PID"),
        ("state", "S"),
        ("threads", "THR"),
        ("time", "TIME+"),
        ("user", "USER"),
    ]
}

// пустая `hint` — встроенная подсказка на языке программы
fn marks() -> [(&'static str, &'static str); 15] {
    [
        ("ascending", "▲"),
        ("battery", "BAT"),
        ("cpu_total", "CPU"),
        ("descending", "▼"),
        ("disk", "Disk"),
        ("down", "↓"),
        ("hint", ""),
        ("load", "Load"),
        ("net", "Net"),
        ("ram", "Mem"),
        ("read", "R"),
        ("root", "/"),
        ("swap", "Swp"),
        ("up", "↑"),
        ("write", "W"),
    ]
}

fn labels() -> Named<String> {
    let list = headers().into_iter().chain(marks());
    let mut found: Named<String> = list
        .map(|(name, text)| (name.to_owned(), text.to_owned()))
        .collect();
    found.sort();
    found
}

// проценты у порогов, у остального — знакоместа, штуки и мс
fn sizes() -> Named<u64> {
    let list = [
        ("core_width", 38),
        ("cpu", 5),
        ("critical_percent", 80),
        ("files", 500),
        ("first_interval_ms", 500),
        ("mem", 5),
        ("memory", 7),
        ("nice", 3),
        ("page_step", 0),
        ("pid", 7),
        ("state", 1),
        ("threads", 4),
        ("time", 8),
        ("user", 9),
        ("warn_percent", 50),
    ];
    list.map(|(name, size)| (name.to_owned(), size)).to_vec()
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

// надписи без управляющих знаков, размеры не шире разумного
fn texts(found: &Table, monitor: &mut Monitor) -> Result<(), ConfigError> {
    if let Some(labels) = found.get::<Option<Table>>("labels")? {
        for pair in labels.pairs::<String, String>() {
            let (name, value) = pair?;
            if value.chars().any(char::is_control) {
                return Err(ConfigError::new("monitor.labels", &name));
            }
            replace(&mut monitor.labels, name, value);
        }
    }
    if let Some(sizes) = found.get::<Option<Table>>("sizes")? {
        for pair in sizes.pairs::<String, u64>() {
            let (name, value) = pair?;
            replace(&mut monitor.sizes, name, value.min(10_000));
        }
    }
    Ok(())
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

impl Monitor {
    /// Надпись по имени; незнакомое имя возвращается как есть.
    pub fn label<'a>(&'a self, name: &'a str) -> &'a str {
        let found = self.labels.iter().find(|l| l.0 == name);
        found.map_or(name, |l| l.1.as_str())
    }

    /// Возвращает заданную ширину или порог по имени.
    pub fn size(&self, name: &str) -> usize {
        let found = self.sizes.iter().find(|s| s.0 == name);
        found.map_or(0, |s| s.1 as usize)
    }
}

fn apply_behavior(found: &Table, monitor: &mut Monitor) -> Result<(), ConfigError> {
    flag(found, "reverse", &mut monitor.reverse)?;
    flag(found, "own_only", &mut monitor.own_only)?;
    flag(found, "tree", &mut monitor.tree)?;
    flag(found, "confirm", &mut monitor.confirm)?;
    flag(found, "confirm_keys", &mut monitor.confirm_keys)?;
    flag(found, "threads", &mut monitor.threads)?;
    flag(found, "signals", &mut monitor.signals)
}

fn apply_timing(found: &Table, monitor: &mut Monitor) -> Result<(), ConfigError> {
    flag(found, "interval_ms", &mut monitor.interval_ms)?;
    // слишком частый опрос сам занял бы процессор
    monitor.interval_ms = monitor.interval_ms.clamp(250, 60_000);
    flag(found, "interval_steps", &mut monitor.interval_steps)?;
    for step in &mut monitor.interval_steps {
        *step = (*step).clamp(250, 60_000);
    }
    Ok(())
}

pub(crate) fn apply(found: &Table, monitor: &mut Monitor) -> Result<(), ConfigError> {
    flag(found, "enabled", &mut monitor.enabled)?;
    command(found, &mut monitor.command)?;
    apply_timing(found, monitor)?;
    flag(found, "panels", &mut monitor.panels)?;
    flag(found, "columns", &mut monitor.columns)?;
    flag(found, "sort", &mut monitor.sort)?;
    apply_behavior(found, monitor)?;
    flag(found, "cpu_columns", &mut monitor.cpu_columns)?;
    text(found, "bar_full", &mut monitor.bar_full)?;
    text(found, "bar_empty", &mut monitor.bar_empty)?;
    text(found, "branch", &mut monitor.branch)?;
    flag(found, "sorts", &mut monitor.sorts)?;
    texts(found, monitor)?;
    tables(found, monitor)
}

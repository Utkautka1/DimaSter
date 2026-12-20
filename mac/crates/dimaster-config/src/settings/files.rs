//! Таблица `files`: команды `l` (список), `show` (файл) и `changes` (diff).

use mlua::Table;

use crate::ConfigError;

/// Список пар «ключ — значение» для таблиц настроек.
pub type Pairs = Vec<(String, String)>;

/// Настройки файловых CLI-утилит из таблицы `files`.
#[derive(Debug, Clone, PartialEq)]
pub struct Files {
    /// Включены ли файловые CLI-утилиты (`files`).
    pub enabled: bool,
    /// Имя команды списка файлов; пустое — не заводить.
    pub list: String,
    /// Имя команды просмотра файла; пустое — не заводить.
    pub show: String,
    /// Имя команды просмотра diff; пустое — не заводить.
    pub changes: String,
    /// Имя команды страниц примеров; пустое — не заводить.
    pub examples: String,
    /// Имя команды поиска по именам файлов.
    pub find: String,
    /// Имя команды поиска по содержимому файлов.
    pub search: String,
    /// Имя команды дерева каталогов.
    pub tree: String,
    /// Максимальная глубина обхода каталогов.
    pub depth: usize,
    /// Максимальное число выводимых строк результата.
    pub results: usize,
    /// Имена папок, в которые не заходить.
    pub skip: Vec<String>,
    /// Искать и среди скрытых файлов.
    pub hidden: bool,
    /// Команда, чей вывод оформляет `changes`; аргументы пользователя добавляются.
    pub diff_command: Vec<String>,
    /// Знаки оформления: `bullet`, `quote`, `branch`, `indent`, `gutter`, `gap`.
    pub symbols: Pairs,
    /// Ширина, когда вывод идёт не в окно.
    pub fallback_width: usize,
    /// Свои страницы примеров: имя → строки `команда  # пояснение`.
    pub pages: Vec<(String, Vec<String>)>,
    /// Показывать ли номера строк при просмотре файла.
    pub line_numbers: bool,
    /// Файлы крупнее не раскрашиваются и не читаются целиком.
    pub show_max_kb: u64,
    /// Расширение → значок; `dir`, `link`, `file` — для самих видов.
    pub icons: Pairs,
    /// Что раскрашивается → параметры SGR; цвета берутся из темы.
    pub styles: Pairs,
    /// Расширение → начало строчного комментария.
    pub comments: Pairs,
    /// Ключевые слова для подсветки синтаксиса.
    pub keywords: Vec<String>,
}

fn pairs(entries: &[(&str, &str)]) -> Pairs {
    let owned = |e: &(&str, &str)| (e.0.to_owned(), e.1.to_owned());
    let mut found: Pairs = entries.iter().map(owned).collect();
    // тот же порядок, что и после чтения настроек
    found.sort();
    found
}

fn icons() -> Pairs {
    pairs(&[
        ("dir", "\u{f07b}"),
        ("link", "\u{f0c1}"),
        ("file", "\u{f15b}"),
        ("rs", "\u{e7a8}"),
        ("py", "\u{e73c}"),
        ("js", "\u{e74e}"),
        ("lua", "\u{e620}"),
        ("md", "\u{f48a}"),
        ("json", "\u{e60b}"),
        ("toml", "\u{e615}"),
        ("sh", "\u{f489}"),
        ("png", "\u{f1c5}"),
        ("jpg", "\u{f1c5}"),
        ("zip", "\u{f410}"),
        ("gz", "\u{f410}"),
    ])
}

fn styles() -> Pairs {
    pairs(&[
        ("directory", "1;34"),
        ("link", "36"),
        ("executable", "32"),
        ("keyword", "35"),
        ("string", "32"),
        ("number", "33"),
        ("comment", "2"),
        ("heading", "1;35"),
        ("code", "36"),
        ("strong", "1"),
        ("gutter", "2"),
        ("added", "32"),
        ("removed", "31"),
        ("added_word", "30;42"),
        ("removed_word", "30;41"),
        ("hunk", "36"),
    ])
}

fn symbols() -> Pairs {
    pairs(&[
        ("bullet", "• "),
        ("quote", "▎"),
        ("branch", "├ "),
        ("indent", "│ "),
        ("gutter", "│"),
        ("gap", "  "),
    ])
}

fn comments() -> Pairs {
    let slashes = ["rs", "js", "ts", "c", "h", "cpp", "go", "java"].map(|e| (e, "//"));
    let hashes = ["py", "sh", "toml", "yaml", "yml", "zsh", "fish"].map(|e| (e, "#"));
    let other = [("lua", "--"), ("sql", "--")];
    let all: Vec<_> = slashes.into_iter().chain(hashes).chain(other).collect();
    pairs(&all)
}

const KEYWORDS: &str = "as async await break case class const continue def do elif else end enum \
    export false fn for from func function if impl import in let local loop match mod mut nil \
    none null pub return self static struct switch then trait true type use var while yield";

fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

impl Default for Files {
    fn default() -> Self {
        Self {
            enabled: true,
            list: "l".to_owned(),
            show: "show".to_owned(),
            changes: "changes".to_owned(),
            examples: "examples".to_owned(),
            find: "ff".to_owned(),
            search: "search".to_owned(),
            tree: "tree".to_owned(),
            depth: 8,
            results: 500,
            hidden: false,
            diff_command: owned(&["git", "diff", "--no-color", "--no-ext-diff"]),
            symbols: symbols(),
            fallback_width: 80,
            skip: owned(&["target", "node_modules", "__pycache__"]),
            pages: Vec::new(),
            line_numbers: true,
            show_max_kb: 2048,
            icons: icons(),
            styles: styles(),
            comments: comments(),
            keywords: KEYWORDS.split_whitespace().map(str::to_owned).collect(),
        }
    }
}

// значения уходят в вывод терминала: управляющие знаки запрещены
fn merge(found: &Table, key: &str, target: &mut Pairs) -> Result<(), ConfigError> {
    let Some(entries) = found.get::<Option<Table>>(key)? else {
        return Ok(());
    };
    for pair in entries.pairs::<String, String>() {
        let (name, value) = pair?;
        let style = key == "styles" && !value.chars().all(|c| c.is_ascii_digit() || c == ';');
        if style || value.chars().any(char::is_control) {
            return Err(ConfigError::new(key, &name));
        }
        target.retain(|t| t.0 != name);
        target.push((name, value));
    }
    target.sort();
    Ok(())
}

fn command(found: &Table, key: &str, target: &mut String) -> Result<(), ConfigError> {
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

fn pages(found: &Table, files: &mut Files) -> mlua::Result<()> {
    let Some(entries) = found.get::<Option<Table>>("pages")? else {
        return Ok(());
    };
    for pair in entries.pairs::<String, Vec<String>>() {
        let (name, lines) = pair?;
        files.pages.retain(|p| p.0 != name);
        files.pages.push((name, lines));
    }
    files.pages.sort();
    Ok(())
}

// поиск и дерево
fn exploring(found: &Table, files: &mut Files) -> Result<(), ConfigError> {
    command(found, "find", &mut files.find)?;
    command(found, "search", &mut files.search)?;
    command(found, "tree", &mut files.tree)?;
    // очень глубокий обход переполнил бы стек
    let depth = found.get::<Option<usize>>("depth")?;
    files.depth = depth
        .unwrap_or(files.depth)
        .min(dimaster_limits::TOOL_DEPTH_MAX.size());
    let results = found.get::<Option<usize>>("results")?;
    files.results = results.unwrap_or(files.results);
    if let Some(names) = found.get::<Option<Vec<String>>>("skip")? {
        files.skip = names;
    }
    Ok(())
}

// оформление и сравнение
fn appearance(found: &Table, files: &mut Files) -> Result<(), ConfigError> {
    let hidden = found.get::<Option<bool>>("hidden")?;
    files.hidden = hidden.unwrap_or(files.hidden);
    if let Some(words) = found.get::<Option<Vec<String>>>("diff_command")? {
        if words.is_empty() {
            return Err(ConfigError::new("files", "diff_command"));
        }
        files.diff_command = words;
    }
    let width = found.get::<Option<usize>>("fallback_width")?;
    files.fallback_width = width.unwrap_or(files.fallback_width);
    merge(found, "symbols", &mut files.symbols)
}

pub(crate) fn apply(found: &Table, files: &mut Files) -> Result<(), ConfigError> {
    if let Some(enabled) = found.get::<Option<bool>>("enabled")? {
        files.enabled = enabled;
    }
    command(found, "list", &mut files.list)?;
    command(found, "show", &mut files.show)?;
    command(found, "changes", &mut files.changes)?;
    command(found, "examples", &mut files.examples)?;
    pages(found, files)?;
    exploring(found, files)?;
    appearance(found, files)?;
    let numbers = found.get::<Option<bool>>("line_numbers")?;
    files.line_numbers = numbers.unwrap_or(files.line_numbers);
    let limit = found.get::<Option<u64>>("show_max_kb")?;
    files.show_max_kb = limit.unwrap_or(files.show_max_kb);
    merge(found, "icons", &mut files.icons)?;
    merge(found, "styles", &mut files.styles)?;
    merge(found, "comments", &mut files.comments)?;
    if let Some(words) = found.get::<Option<Vec<String>>>("keywords")? {
        files.keywords = words;
    }
    Ok(())
}

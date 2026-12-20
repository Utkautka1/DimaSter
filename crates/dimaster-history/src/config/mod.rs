//! Настройки нативной истории `dimaster-history` с загрузкой из `ui/history.lua`.

pub mod lua;

use std::path::Path;

use dimaster_config::Theme;

/// Область фильтрации записей истории на экране `Search`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterMode {
    /// Все записи со всех каталогов, сессий и хостов.
    #[default]
    Global,
    /// Только записи с текущего хоста.
    Host,
    /// Только записи текущей сессии shell.
    Session,
    /// Только записи из текущего каталога.
    Directory,
}

impl FilterMode {
    /// Переключает режим фильтрации по кругу (`GLOBAL -> HOST -> SESSION -> DIRECTORY`).
    pub fn next(self) -> Self {
        match self {
            Self::Global => Self::Host,
            Self::Host => Self::Session,
            Self::Session => Self::Directory,
            Self::Directory => Self::Global,
        }
    }

    /// Короткое имя режима для строки статуса в TUI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "GLOBAL",
            Self::Host => "HOST",
            Self::Session => "SESSION",
            Self::Directory => "DIRECTORY",
        }
    }

    /// Разбирает имя режима из строки (CLI или Lua).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "global" => Some(Self::Global),
            "host" => Some(Self::Host),
            "session" => Some(Self::Session),
            "directory" | "dir" | "cwd" => Some(Self::Directory),
            _ => None,
        }
    }
}

/// Режим сопоставления поискового запроса (`Ctrl+S`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchMode {
    /// Подстрока без учёта регистра.
    #[default]
    FullText,
    /// Совпадение с начала команды.
    Prefix,
    /// Нечёткий поиск по порядку символов (subsequence).
    Fuzzy,
}

impl SearchMode {
    /// Переключает режим поиска по кругу.
    pub fn next(self) -> Self {
        match self {
            Self::FullText => Self::Prefix,
            Self::Prefix => Self::Fuzzy,
            Self::Fuzzy => Self::FullText,
        }
    }

    /// Короткое имя для строки состояния.
    pub fn label(self) -> &'static str {
        match self {
            Self::FullText => "FULL",
            Self::Prefix => "PREFIX",
            Self::Fuzzy => "FUZZY",
        }
    }
}

/// Порядок отображения команд на экране `Search`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListOrder {
    /// Новейшие команды снизу, прямо над строкой поиска (как в Atuin).
    #[default]
    BottomUp,
    /// Новейшие команды сверху, под заголовком.
    TopDown,
}

impl ListOrder {
    /// Разбирает направление списка из строки Lua-конфига.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "bottom_up" | "bottom-up" | "up" | "inverted" => Some(Self::BottomUp),
            "top_down" | "top-down" | "down" | "normal" => Some(Self::TopDown),
            _ => None,
        }
    }
}

/// Полная конфигурация TUI-истории и её цветовой схемы.
#[derive(Debug, Clone)]
pub struct HistoryConfig {
    /// Включена ли подсистема истории целиком (`false` — полное отключение).
    pub enabled: bool,
    /// Разрешена ли запись новых команд в базу (`false` — режим только чтения).
    pub record_enabled: bool,
    /// Включён ли экран `Inspect` (`Ctrl+O`).
    pub inspect_enabled: bool,
    /// Включён ли экран `Output` (`Enter` в `Inspect`).
    pub output_enabled: bool,
    /// Направление списка команд (`bottom_up` по умолчанию).
    pub list_order: ListOrder,
    /// `←`/`→` в `Search` вставляют выбранную команду как `Tab` (по умолчанию `true`).
    pub arrows_edit: bool,
    /// Автоматически сохранять вывод команд из PTY терминала в SQLite (без демона).
    pub capture_output: bool,
    /// Подстроки команд, которые не записываются в историю (приватность).
    pub ignore_commands: Vec<String>,
    /// Необязательный пользовательский путь к SQLite-базе.
    pub db_path: Option<String>,
    /// Заголовок главного экрана `Search`.
    pub title: String,
    /// Стартовый режим фильтрации.
    pub filter_mode: FilterMode,
    /// Максимум записей, загружаемых в один экран поиска.
    pub max_results: usize,
    /// Максимальный размер сохраняемого вывода команды (байт).
    pub max_output_bytes: usize,
    /// Показывать ли цветную длительность выполнения.
    pub show_duration: bool,
    /// Показывать ли относительное время (`5m ago`, `2d ago`).
    pub show_time: bool,
    /// Цвет акцента/заголовка (`#rrggbb`).
    pub accent_fg: String,
    /// Цвет приглушённого текста (`#rrggbb`).
    pub muted_fg: String,
    /// Цвет успешной длительности (`#rrggbb`).
    pub ok_fg: String,
    /// Цвет ошибки (`exit != 0`, `#rrggbb`).
    pub err_fg: String,
    /// Цвет времени (`#rrggbb`).
    pub time_fg: String,
    /// Цвет выделенной строки (фон, `#rrggbb`).
    pub select_bg: String,
}

impl HistoryConfig {
    /// Создаёт конфигурацию по умолчанию в цветах активной темы терминала.
    pub fn from_theme(theme: &Theme) -> Self {
        Self {
            enabled: true,
            record_enabled: true,
            inspect_enabled: true,
            output_enabled: true,
            list_order: ListOrder::BottomUp,
            arrows_edit: true,
            capture_output: true,
            ignore_commands: Vec::new(),
            db_path: None,
            title: "DimaSter History".to_owned(),
            filter_mode: FilterMode::Global,
            max_results: 500,
            max_output_bytes: 256 * 1024,
            show_duration: true,
            show_time: true,
            accent_fg: hex(theme.ansi[5]),
            muted_fg: hex(theme.ansi[8]),
            ok_fg: hex(theme.ansi[2]),
            err_fg: hex(theme.ansi[1]),
            time_fg: hex(theme.ansi[4]),
            select_bg: hex(theme.ansi[0]),
        }
    }

    /// Проверяет, должна ли команда записываться с учётом `enabled`, `record_enabled` и `ignore_commands`.
    pub fn allows_record(&self, command: &str) -> bool {
        if !self.enabled || !self.record_enabled {
            return false;
        }
        !self
            .ignore_commands
            .iter()
            .any(|pat| !pat.is_empty() && command.contains(pat.as_str()))
    }
}

/// Форматирует packed RGB в `#rrggbb`.
pub fn hex(color: u32) -> String {
    format!("#{:06x}", color & 0x00ff_ffff)
}

/// Загружает конфиг из стандартного каталога настроек DimaSter (`ui/history.lua`).
pub fn load_config(theme: &Theme) -> HistoryConfig {
    match dimaster_config::config_dir() {
        Some(dir) => load_config_from_dir(&dir, theme),
        None => HistoryConfig::from_theme(theme),
    }
}

/// Загружает конфиг из указанного каталога (удобно для тестов).
pub fn load_config_from_dir(dir: &Path, theme: &Theme) -> HistoryConfig {
    let mut cfg = HistoryConfig::from_theme(theme);
    let path = dimaster_config::resolve_config_file(dir, "ui/history.lua", "history.lua");
    if let Some(p) = path
        && let Ok(text) = std::fs::read_to_string(&p)
    {
        let _ = lua::apply_lua(&mut cfg, &text, theme);
    }
    cfg
}

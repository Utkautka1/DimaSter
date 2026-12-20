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

    /// Разбирает режим поиска из строки (CLI или Lua).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "full" | "fulltext" => Some(Self::FullText),
            "prefix" => Some(Self::Prefix),
            "fuzzy" => Some(Self::Fuzzy),
            _ => None,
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

/// Настраиваемые строки и подсказки интерфейса `dimaster-history`.
#[derive(Debug, Clone)]
pub struct HistoryTexts {
    /// Подсказка клавиш на экране `Search`.
    pub search_hint: String,
    /// Подсказка клавиш на экране `Inspect`.
    pub inspect_hint: String,
    /// Подсказка клавиш на экране `Output`.
    pub output_hint: String,
    /// Заголовок рамки выбранного запуска.
    pub selected_title: String,
    /// Заголовок рамки экрана вывода.
    pub output_title: String,
    /// Уведомление при копировании команды.
    pub copied_notice: String,
    /// Уведомление при удалении записи.
    pub deleted_notice: String,
}

impl Default for HistoryTexts {
    fn default() -> Self {
        Self {
            search_hint: "<esc>: exit  <tab>: edit  <enter>: run  <alt+1..9>: quick  <ctrl-o>: inspect  <ctrl-r>: filter  <ctrl-s>: mode  <ctrl-y>: copy".to_owned(),
            inspect_hint: "<enter>: output  <tab>: edit  <esc>: search  <r/s/t>: views  <ctrl-y>: copy  <ctrl-d>: delete".to_owned(),
            output_hint: "<esc>: back  <up/down>: scroll  <pgup/pgdn>: page  <home/end>: jump  <tab>: edit".to_owned(),
            selected_title: "Selected run".to_owned(),
            output_title: "Output".to_owned(),
            copied_notice: "Copied command".to_owned(),
            deleted_notice: "Deleted entry".to_owned(),
        }
    }
}

/// Настраиваемые символы рамок TUI.
#[derive(Debug, Clone)]
pub struct BoxChars {
    /// Левый верхний угол.
    pub top_left: char,
    /// Правый верхний угол.
    pub top_right: char,
    /// Левый нижний угол.
    pub bottom_left: char,
    /// Правый нижний угол.
    pub bottom_right: char,
    /// Горизонтальная линия.
    pub horizontal: char,
    /// Вертикальная линия.
    pub vertical: char,
}

impl Default for BoxChars {
    fn default() -> Self {
        Self {
            top_left: '╭',
            top_right: '╮',
            bottom_left: '╰',
            bottom_right: '╯',
            horizontal: '─',
            vertical: '│',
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
    /// Привязывать ли стрелку вверх (`↑`) к открытию истории в `init`.
    pub up_arrow: bool,
    /// Подстроки команд, которые не записываются в историю (приватность).
    pub ignore_commands: Vec<String>,
    /// Необязательный пользовательский путь к SQLite-базе.
    pub db_path: Option<String>,
    /// Заголовок главного экрана `Search`.
    pub title: String,
    /// Стартовый режим фильтрации.
    pub filter_mode: FilterMode,
    /// Стартовый режим сопоставления (`full`, `prefix`, `fuzzy`).
    pub search_mode: SearchMode,
    /// Максимум записей, загружаемых в один экран поиска.
    pub max_results: usize,
    /// Максимум записей во вкладках `Inspect` (`Runs`/`Session`).
    pub max_inspect_rows: usize,
    /// Число команд в топе вкладки `Stats`.
    pub stats_top_limit: usize,
    /// Шаг `PgUp`/`PgDn` в списках `Search` и `Inspect`.
    pub list_page_step: usize,
    /// Шаг `PgUp`/`PgDn` на экране `Output`.
    pub output_page_step: usize,
    /// Максимальный размер сохраняемого вывода команды (байт).
    pub max_output_bytes: usize,
    /// Показывать ли цветную длительность выполнения.
    pub show_duration: bool,
    /// Показывать ли относительное время (`5m ago`, `2d ago`).
    pub show_time: bool,
    /// Показывать ли нумерацию быстрого выбора `1–9`.
    pub show_numbers: bool,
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
    /// Тексты и подсказки интерфейса.
    pub texts: HistoryTexts,
    /// Символы отрисовки рамок.
    pub box_chars: BoxChars,
}

impl HistoryConfig {
    /// Создаёт конфигурацию по умолчанию в цветах активной темы терминала.
    pub fn from_theme(theme: &Theme) -> Self {
        let mut cfg = Self::with_defaults();
        cfg.apply_theme_colors(theme);
        cfg
    }

    fn apply_theme_colors(&mut self, theme: &Theme) {
        self.accent_fg = hex(theme.ansi[5]);
        self.muted_fg = hex(theme.ansi[8]);
        self.ok_fg = hex(theme.ansi[2]);
        self.err_fg = hex(theme.ansi[1]);
        self.time_fg = hex(theme.ansi[4]);
        self.select_bg = hex(theme.ansi[0]);
    }

    fn with_defaults() -> Self {
        Self {
            enabled: true, record_enabled: true, inspect_enabled: true, output_enabled: true,
            list_order: ListOrder::BottomUp, arrows_edit: true, capture_output: true,
            up_arrow: true, ignore_commands: Vec::new(), db_path: None,
            title: "DimaSter History".to_owned(),
            filter_mode: FilterMode::Global, search_mode: SearchMode::FullText,
            max_results: 500, max_inspect_rows: 200, stats_top_limit: 20,
            list_page_step: 10, output_page_step: 15, max_output_bytes: 256 * 1024,
            show_duration: true, show_time: true, show_numbers: true,
            accent_fg: String::new(), muted_fg: String::new(), ok_fg: String::new(),
            err_fg: String::new(), time_fg: String::new(), select_bg: String::new(),
            texts: HistoryTexts::default(), box_chars: BoxChars::default(),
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

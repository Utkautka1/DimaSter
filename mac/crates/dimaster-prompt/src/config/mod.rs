//! Конфигурация нативного приглашения и загрузка из Lua / `starship.toml`.

pub mod defaults;
pub mod lua;
pub mod starship;

use std::collections::HashMap;
use std::path::Path;

use dimaster_config::Theme;

/// Оформление одного сегмента-«пилюли».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleStyle {
    /// Включён ли модуль.
    pub enabled: bool,
    /// Цвет фона в формате `#rrggbb` (или пустая строка для прозрачного).
    pub bg: String,
    /// Цвет текста в формате `#rrggbb`.
    pub fg: String,
    /// Жирное начертание текста.
    pub bold: bool,
    /// Символ-иконка перед текстом модуля.
    pub symbol: String,
}

/// Настройки отображения пути в модуле `directory`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryConfig {
    /// Стиль сегмента каталога.
    pub style: ModuleStyle,
    /// Максимальное число сегментов пути до усечения.
    pub truncation_length: usize,
    /// Префикс при усечении длинного пути.
    pub truncation_symbol: String,
    /// Подмены имён папок (например, `Downloads` -> иконка).
    pub substitutions: HashMap<String, String>,
}

/// Настраиваемые символы для модуля `git_status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitStatusSymbols {
    /// Конфликт слияния.
    pub conflicted: String,
    /// Впереди удалённой ветки.
    pub ahead: String,
    /// Позади удалённой ветки.
    pub behind: String,
    /// Ветви разошлись.
    pub diverged: String,
    /// Изменённые отслеживаемые файлы (по умолчанию `!`).
    pub modified: String,
    /// Неотслеживаемые новые файлы (по умолчанию `?`).
    pub untracked: String,
    /// Файлы в индексе (staged).
    pub staged: String,
    /// Удалённые файлы.
    pub deleted: String,
    /// Переименованные файлы.
    pub renamed: String,
    /// Наличие элементов в stash.
    pub stashed: String,
}

/// Настройки символа приглашения (`character`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterConfig {
    /// Включён ли модуль.
    pub enabled: bool,
    /// Символ при успешной предыдущей команде.
    pub success_symbol: String,
    /// Цвет символа при успехе (`#rrggbb`).
    pub success_fg: String,
    /// Символ при ошибке предыдущей команды.
    pub error_symbol: String,
    /// Цвет символа при ошибке (`#rrggbb`).
    pub error_fg: String,
}

/// Настройки одного языкового модуля (`rust`, `python`, `nodejs`, ...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageConfig {
    /// Стиль сегмента языка.
    pub style: ModuleStyle,
    /// Вызывать ли внешний компилятор/рантайм для чтения версии.
    pub detect_version: bool,
}

/// Полная конфигурация нативного приглашения.
#[derive(Debug, Clone)]
pub struct PromptConfig {
    /// Включено ли приглашение целиком (`false` — полное отключение).
    pub enabled: bool,
    /// Порядок модулей через шаблон (`$username$directory$git_branch...`).
    pub format: String,
    /// Пустая строка перед приглашением (как `add_newline` в Starship).
    pub add_newline: bool,
    /// Перенос строки перед символом приглашения.
    pub line_break: bool,
    /// Левый разделитель пилюли (Powerline rounded cap).
    pub left_cap: String,
    /// Правый разделитель пилюли (Powerline rounded cap).
    pub right_cap: String,
    /// Разделитель между соседними пилюлями (по умолчанию пробел).
    pub separator: String,
    /// Стиль модуля `username`.
    pub username: ModuleStyle,
    /// Стиль модуля `username` для пользователя `root`.
    pub username_root: ModuleStyle,
    /// Показывать ли имя пользователя всегда.
    pub username_show_always: bool,
    /// Настройки модуля `directory`.
    pub directory: DirectoryConfig,
    /// Стиль модуля `git_branch`.
    pub git_branch: ModuleStyle,
    /// Стиль модуля `git_status`.
    pub git_status: ModuleStyle,
    /// Символы статусов git.
    pub git_symbols: GitStatusSymbols,
    /// Языковые модули, индексированные по имени (`rust`, `python`, ...).
    pub languages: HashMap<String, LanguageConfig>,
    /// Стиль модуля `cmd_duration`.
    pub cmd_duration: ModuleStyle,
    /// Порог в миллисекундах, начиная с которого показывается `cmd_duration`.
    pub cmd_duration_min_ms: u64,
    /// Стиль модуля `status` (ненулевой код выхода).
    pub status: ModuleStyle,
    /// Стиль модуля `time`.
    pub time: ModuleStyle,
    /// Настройки символа приглашения.
    pub character: CharacterConfig,
    /// Дополнительные пользовательские сегменты из Lua (`extra_segments`).
    pub extra_segments: Vec<String>,
}

/// Загружает конфиг из стандартного каталога настроек DimaSter.
///
/// Приоритет: `ui/prompt.lua` -> `ui/starship.toml` / `starship.toml` -> дефолт.
pub fn load_config(theme: &Theme) -> PromptConfig {
    match dimaster_config::config_dir() {
        Some(dir) => load_config_from_dir(&dir, theme),
        None => defaults::default_config(theme),
    }
}

/// Загружает конфиг из указанного каталога (удобно для тестов).
pub fn load_config_from_dir(config_dir: &Path, theme: &Theme) -> PromptConfig {
    let mut cfg = defaults::default_config(theme);
    let starship =
        dimaster_config::resolve_config_file(config_dir, "ui/starship.toml", "starship.toml");
    if let Some(path) = starship
        && let Ok(text) = std::fs::read_to_string(&path)
    {
        starship::apply_toml(&mut cfg, &text);
    }
    let lua_path = dimaster_config::resolve_config_file(config_dir, "ui/prompt.lua", "prompt.lua");
    if let Some(path) = lua_path
        && let Ok(text) = std::fs::read_to_string(&path)
    {
        let _ = lua::apply_lua(&mut cfg, &text, theme);
    }
    cfg
}

#![forbid(unsafe_code)]
//! Настройки интеграции с macOS, полностью задаваемые через Lua.
//!
//! Модуль компилируется и загружается одинаково на всех платформах, чтобы один и тот же
//! пользовательский конфиг с секцией `macos = { ... }` работал без ошибок и на Linux.

use mlua::{Table, Value};

/// Поведение клавиши Option на macOS (как самостоятельной клавиши или как Alt/Meta).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum OptionAsAlt {
    /// Оставить стандартное поведение macOS для ввода специальных символов.
    #[default]
    None,
    /// Превращать только левую клавишу Option в Alt.
    Left,
    /// Превращать только правую клавишу Option в Alt.
    Right,
    /// Превращать обе клавиши Option в Alt.
    Both,
}

impl OptionAsAlt {
    /// Разбирает значение `macos.option_as_alt` без учёта регистра.
    ///
    /// Возвращает `None` для неизвестных строк, чтобы парсер безопасно откатился к умолчанию.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "none" => Some(Self::None),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "both" => Some(Self::Both),
            _ => None,
        }
    }

    /// Возвращает каноническое строковое имя варианта для диагностики и логов.
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Left => "left",
            Self::Right => "right",
            Self::Both => "both",
        }
    }
}

/// Стиль системной полосы заголовка окна на macOS.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum MacosTitlebar {
    /// Обычная видимая полоса заголовка macOS.
    #[default]
    Visible,
    /// Прозрачный заголовок, сливающийся с фоном окна.
    Transparent,
    /// Скрытая полоса заголовка.
    Hidden,
}

impl MacosTitlebar {
    /// Разбирает значение `macos.titlebar` без учёта регистра.
    ///
    /// Возвращает `None` для неизвестных строк, чтобы парсер безопасно откатился к умолчанию.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "visible" => Some(Self::Visible),
            "transparent" => Some(Self::Transparent),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }

    /// Возвращает каноническое строковое имя варианта для диагностики и логов.
    pub fn name(self) -> &'static str {
        match self {
            Self::Visible => "visible",
            Self::Transparent => "transparent",
            Self::Hidden => "hidden",
        }
    }
}

/// Платформенные настройки macOS, доступные из Lua-таблицы `macos`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacosConfig {
    /// Какие клавиши Option интерпретировать как Alt.
    pub option_as_alt: OptionAsAlt,
    /// Обрабатывать Command как Control в терминальных сочетаниях.
    pub cmd_as_ctrl: bool,
    /// Оформление системного заголовка окна.
    pub titlebar: MacosTitlebar,
    /// Включить эффект прозрачного размытия (vibrancy) под окном.
    pub vibrancy: bool,
    /// Использовать нативный полноэкранный режим macOS (отдельный Space).
    pub native_fullscreen: bool,
    /// Показывать системное меню приложения в верхней панели macOS.
    pub native_menu: bool,
    /// Завершать процесс после закрытия последнего окна.
    pub quit_on_last_window: bool,
    /// Команда открытия ссылок и файлов (по умолчанию `"open"`).
    pub open_command: String,
    /// Необязательная команда показа системных уведомлений.
    pub notify_command: Option<String>,
    /// Включить сглаживание шрифтов средствами платформы.
    pub font_smoothing: bool,
}

impl Default for MacosConfig {
    fn default() -> Self {
        Self {
            option_as_alt: OptionAsAlt::None,
            cmd_as_ctrl: false,
            titlebar: MacosTitlebar::Visible,
            vibrancy: false,
            native_fullscreen: true,
            native_menu: true,
            quit_on_last_window: true,
            open_command: "open".to_owned(),
            notify_command: None,
            font_smoothing: true,
        }
    }
}

/// Читает булево поле строго по типу `Value::Boolean`, отвергая строки и числа.
fn read_bool(table: &Table, key: &str, default: bool) -> bool {
    match table.get::<Value>(key) {
        Ok(Value::Boolean(value)) => value,
        Ok(Value::Nil) => default,
        Ok(other) => {
            log::warn!("macos.{key}: ожидался bool, получено {other:?}, используется {default}");
            default
        }
        Err(err) => {
            log::warn!("macos.{key}: ошибка чтения ({err}), используется {default}");
            default
        }
    }
}

/// Читает непустую строку строго по типу `Value::String` с откатом к умолчанию.
fn read_string(table: &Table, key: &str, default: String) -> String {
    match table.get::<Value>(key) {
        Ok(Value::String(raw)) => match raw.to_str() {
            Ok(s) if !s.is_empty() => s.to_owned(),
            _ => default,
        },
        Ok(Value::Nil) => default,
        Ok(other) => {
            log::warn!(
                "macos.{key}: ожидалась строка, получено {other:?}, используется '{default}'"
            );
            default
        }
        Err(err) => {
            log::warn!("macos.{key}: ошибка чтения ({err}), используется '{default}'");
            default
        }
    }
}

/// Читает необязательную строку; пустая строка считается отсутствием команды.
fn read_opt_string(table: &Table, key: &str, default: Option<String>) -> Option<String> {
    match table.get::<Value>(key) {
        Ok(Value::String(raw)) => raw
            .to_str()
            .ok()
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        Ok(Value::Nil) => default,
        Ok(other) => {
            log::warn!("macos.{key}: ожидалась строка, получено {other:?}, поле сброшено");
            None
        }
        Err(err) => {
            log::warn!("macos.{key}: ошибка чтения ({err}), поле сброшено");
            None
        }
    }
}

/// Разбирает enum-поле строго по строке; при неверном типе или имени пишет предупреждение.
fn read_enum<T: Copy>(
    table: &Table,
    key: &str,
    default: T,
    parser: fn(&str) -> Option<T>,
    fallback_name: &str,
) -> T {
    match table.get::<Value>(key) {
        Ok(Value::Nil) => default,
        Ok(Value::String(raw)) => match raw.to_str().ok().as_deref().and_then(parser) {
            Some(parsed) => parsed,
            None => {
                log::warn!(
                    "macos.{key}: неизвестное значение {raw:?}, используется '{fallback_name}'"
                );
                default
            }
        },
        other => {
            log::warn!("macos.{key}: неверный тип ({other:?}), используется '{fallback_name}'");
            default
        }
    }
}

fn parse_option_as_alt(table: &Table, default: OptionAsAlt) -> OptionAsAlt {
    read_enum(
        table,
        "option_as_alt",
        default,
        OptionAsAlt::parse,
        default.name(),
    )
}

fn parse_titlebar(table: &Table, default: MacosTitlebar) -> MacosTitlebar {
    read_enum(
        table,
        "titlebar",
        default,
        MacosTitlebar::parse,
        default.name(),
    )
}

/// Разбирает Lua-таблицу `macos` в [`MacosConfig`] с безопасным откатом к умолчаниям.
///
/// Неизвестные значения enum и неверные типы не прерывают загрузку всего конфига,
/// а фиксируются через `log::warn!`, чтобы пользователь мог безопасно переносить конфиг между ОС.
pub fn parse_macos_table(table: &Table) -> MacosConfig {
    let d = MacosConfig::default();
    MacosConfig {
        option_as_alt: parse_option_as_alt(table, d.option_as_alt),
        cmd_as_ctrl: read_bool(table, "cmd_as_ctrl", d.cmd_as_ctrl),
        titlebar: parse_titlebar(table, d.titlebar),
        vibrancy: read_bool(table, "vibrancy", d.vibrancy),
        native_fullscreen: read_bool(table, "native_fullscreen", d.native_fullscreen),
        native_menu: read_bool(table, "native_menu", d.native_menu),
        quit_on_last_window: read_bool(table, "quit_on_last_window", d.quit_on_last_window),
        open_command: read_string(table, "open_command", d.open_command),
        notify_command: read_opt_string(table, "notify_command", d.notify_command),
        font_smoothing: read_bool(table, "font_smoothing", d.font_smoothing),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlua::Lua;

    fn table_from(lua: &Lua, src: &str) -> Table {
        lua.load(src).eval().expect("valid lua table")
    }

    #[test]
    fn defaults_match_spec() {
        let cfg = MacosConfig::default();
        assert_eq!(cfg.option_as_alt, OptionAsAlt::None);
        assert!(!cfg.cmd_as_ctrl);
        assert_eq!(cfg.titlebar, MacosTitlebar::Visible);
        assert!(!cfg.vibrancy);
        assert!(cfg.native_fullscreen);
        assert!(cfg.native_menu);
        assert!(cfg.quit_on_last_window);
        assert_eq!(cfg.open_command, "open");
        assert_eq!(cfg.notify_command, None);
        assert!(cfg.font_smoothing);
    }

    #[test]
    fn option_as_alt_variants_roundtrip() {
        let cases = [
            ("none", OptionAsAlt::None),
            ("left", OptionAsAlt::Left),
            ("right", OptionAsAlt::Right),
            ("both", OptionAsAlt::Both),
            ("LEFT", OptionAsAlt::Left),
        ];
        for (raw, expected) in cases {
            assert_eq!(OptionAsAlt::parse(raw), Some(expected));
        }
        assert_eq!(OptionAsAlt::None.name(), "none");
        assert_eq!(OptionAsAlt::Left.name(), "left");
        assert_eq!(OptionAsAlt::Right.name(), "right");
        assert_eq!(OptionAsAlt::Both.name(), "both");
        assert_eq!(OptionAsAlt::parse("middle"), None);
    }

    #[test]
    fn titlebar_variants_roundtrip() {
        let cases = [
            ("visible", MacosTitlebar::Visible),
            ("transparent", MacosTitlebar::Transparent),
            ("hidden", MacosTitlebar::Hidden),
            ("HIDDEN", MacosTitlebar::Hidden),
        ];
        for (raw, expected) in cases {
            assert_eq!(MacosTitlebar::parse(raw), Some(expected));
        }
        assert_eq!(MacosTitlebar::Visible.name(), "visible");
        assert_eq!(MacosTitlebar::Transparent.name(), "transparent");
        assert_eq!(MacosTitlebar::Hidden.name(), "hidden");
        assert_eq!(MacosTitlebar::parse("floating"), None);
    }

    #[test]
    fn parses_all_fields_from_lua() {
        let lua = Lua::new();
        let src = r#"return {
            option_as_alt = "both", cmd_as_ctrl = true, titlebar = "transparent",
            vibrancy = true, native_fullscreen = false, native_menu = false,
            quit_on_last_window = false, open_command = "/usr/bin/open",
            notify_command = "terminal-notifier", font_smoothing = false,
        }"#;
        let expected = MacosConfig {
            option_as_alt: OptionAsAlt::Both,
            cmd_as_ctrl: true,
            titlebar: MacosTitlebar::Transparent,
            vibrancy: true,
            native_fullscreen: false,
            native_menu: false,
            quit_on_last_window: false,
            open_command: "/usr/bin/open".to_owned(),
            notify_command: Some("terminal-notifier".to_owned()),
            font_smoothing: false,
        };
        assert_eq!(parse_macos_table(&table_from(&lua, src)), expected);
    }

    #[test]
    fn invalid_values_and_wrong_types_fall_back_safely() {
        let lua = Lua::new();
        let src = r#"
            return {
                option_as_alt = "invalid",
                titlebar = "weird",
                cmd_as_ctrl = "yes",
                open_command = "",
                notify_command = "",
                vibrancy = 123,
            }
        "#;
        let cfg = parse_macos_table(&table_from(&lua, src));
        assert_eq!(cfg.option_as_alt, OptionAsAlt::None);
        assert_eq!(cfg.titlebar, MacosTitlebar::Visible);
        assert!(!cfg.cmd_as_ctrl);
        assert_eq!(cfg.open_command, "open");
        assert_eq!(cfg.notify_command, None);
        assert!(!cfg.vibrancy);
    }

    #[test]
    fn empty_table_returns_defaults() {
        let lua = Lua::new();
        let cfg = parse_macos_table(&table_from(&lua, "return {}"));
        assert_eq!(cfg, MacosConfig::default());
    }
}

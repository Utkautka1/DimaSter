//! Контекст одного вызова приглашения: путь, пользователь, статус и тема.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dimaster_config::Theme;

/// Поддерживаемые оболочки для экранирования ANSI и генерации init-скриптов.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShellKind {
    /// Zsh: ANSI-коды оборачиваются в `%{...%}`.
    #[default]
    Zsh,
    /// Bash: ANSI-коды оборачиваются в `\[...\]`.
    Bash,
    /// Fish: ANSI-коды выводятся напрямую без обёрток.
    Fish,
    /// Сырой вывод без shell-экранирования (для тестов и отладки).
    Plain,
}

impl ShellKind {
    /// Разбирает имя оболочки из CLI-аргумента.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "zsh" => Some(Self::Zsh),
            "bash" => Some(Self::Bash),
            "fish" => Some(Self::Fish),
            "plain" | "raw" | "dimash" => Some(Self::Plain),
            _ => None,
        }
    }
}

/// Входные данные для рендера одной строки приглашения.
#[derive(Debug, Clone)]
pub struct Context {
    /// Текущий рабочий каталог.
    pub cwd: PathBuf,
    /// Домашний каталог пользователя для сокращения до `~`.
    pub home: Option<PathBuf>,
    /// Имя текущего пользователя.
    pub user: String,
    /// Код завершения предыдущей команды.
    pub exit_code: i32,
    /// Длительность предыдущей команды в миллисекундах.
    pub duration_ms: Option<u64>,
    /// Активная оболочка, для которой экранируются escape-последовательности.
    pub shell: ShellKind,
    /// Активная тема терминала (используется в Lua и для дефолтных цветов).
    pub theme: Theme,
    /// Готовое время в формате `HH:MM` (если `None`, вычисляется из системных часов).
    pub time_override: Option<String>,
    /// Переменные окружения, видимые из Lua-хуков.
    pub env: HashMap<String, String>,
}

impl Context {
    /// Собирает контекст из текущего окружения процесса.
    pub fn from_env(theme: Theme, shell: ShellKind) -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .unwrap_or_else(|_| "user".to_owned());
        Self {
            cwd,
            home,
            user,
            exit_code: 0,
            duration_ms: None,
            shell,
            theme,
            time_override: None,
            env: std::env::vars().collect(),
        }
    }

    /// Возвращает отображаемое время в формате `HH:MM`.
    pub fn display_time(&self) -> String {
        if let Some(time) = &self.time_override {
            return time.clone();
        }
        current_hhmm()
    }
}

/// Возвращает локальное (при наличии `TZ`/UTC-смещения) или UTC-время `HH:MM`.
fn current_hhmm() -> String {
    if let Ok(output) = std::process::Command::new("date").arg("+%H:%M").output()
        && output.status.success()
    {
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !text.is_empty() {
            return text;
        }
    }
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let hours = (secs / 3600) % 24;
    let mins = (secs / 60) % 60;
    format!("{hours:02}:{mins:02}")
}

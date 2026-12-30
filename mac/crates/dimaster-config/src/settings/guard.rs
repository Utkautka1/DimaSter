//! Таблица `paste_guard`: правила, по которым опасная команда требует
//! подтверждения при вставке и при `Enter`. Шаблоны — регулярные выражения
//! (синтаксис `regex`).

use mlua::Table;
use regex::Regex;

use crate::ConfigError;

/// Правило: по имени его можно заменить или отключить.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardRule {
    /// Уникальное имя правила.
    pub name: String,
    /// Регулярное выражение для распознавания опасной команды.
    pub pattern: String,
    /// Что показывается человеку: «зачем это опасно».
    pub reason: String,
    /// `true` — мягкое предупреждение: подтверждает и `Enter`, не только `y`.
    pub warn: bool,
}

/// Настройки защиты от вставки и запуска опасных команд.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guard {
    /// Включить ли проверку команд.
    pub enabled: bool,
    /// Строгое подтверждение для обычных правил; `false` — все как мягкие.
    pub strict: bool,
    /// Проверять и команду, набранную руками, при `Enter`.
    pub check_typed: bool,
    /// Действующий и пользовательский набор правил.
    pub rules: Vec<GuardRule>,
    /// Имена встроенных правил, которые не действуют.
    pub disabled: Vec<String>,
    /// Текст, подходящий под такое выражение, правилами не проверяется.
    pub allow: Vec<String>,
    /// Подсказка для мягкого предупреждения при вставке (`{reason}`).
    pub prompt: String,
    /// Подсказка для строгого предупреждения при вставке (`{reason}`).
    pub prompt_strict: String,
    /// То же при `Enter` (выполнить), а не при вставке.
    pub prompt_run: String,
    /// Подсказка для строгого предупреждения при `Enter` (`{reason}`).
    pub prompt_run_strict: String,
}

// имя, шаблон, причина и мягкость; порядок как после чтения настроек
const RULES: [(&str, &str, &str, bool); 12] = [
    (
        "chmod_root",
        r"\b(?:chmod|chown)\s+(?:-\S+\s+)*-R\b[^\n]*\s/(?:\s|$)",
        "рекурсивная смена прав от корня",
        false,
    ),
    (
        "dd_device",
        r"\bdd\b[^\n]*\bof=/dev/",
        "dd пишет прямо на устройство",
        false,
    ),
    (
        "drop_sql",
        r"(?i)\b(?:drop\s+(?:database|table)|truncate\s+table)\b",
        "удаление данных в SQL",
        true,
    ),
    ("fork_bomb", r":\(\)\s*\{\s*:\s*\|\s*:", "форк-бомба", false),
    (
        "git_force",
        r"\bgit\s+push\b[^\n]*\s(?:--force\b|-f\b)",
        "принудительная отправка в git",
        true,
    ),
    (
        "git_reset_hard",
        r"\bgit\s+reset\s+--hard\b",
        "git reset --hard стирает правки",
        true,
    ),
    (
        "mkfs",
        r"\bmkfs(?:\.\w+)?\b",
        "создание файловой системы стирает диск",
        false,
    ),
    (
        "pipe_to_shell",
        r"\b(?:curl|wget)\b[^\n|]*\|\s*(?:sudo\s+)?(?:ba|z|da|fi)?sh\b",
        "скрипт из сети сразу в shell",
        false,
    ),
    (
        "redirect_device",
        r">\s*/dev/(?:sd|nvme|hd|vd)",
        "запись прямо на диск",
        false,
    ),
    (
        "rm_recursive",
        r"\brm\s+(?:-\S+\s+)*(?:-[A-Za-z]*[rR][A-Za-z]*|--recursive)\b",
        "рекурсивное удаление",
        true,
    ),
    // корень, домашняя папка, «всё здесь» и системные каталоги: тут ошибка не прощается
    (
        "rm_root",
        r"\brm\s+(?:-\S+\s+)*(?:-[A-Za-z]*[rR][A-Za-z]*|--recursive)\b(?:\s+-\S+)*\s+(?:/\*?|~/?\*?|\$HOME/?\*?|\*|\.\.?/?|/(?:etc|usr|var|bin|boot|home|lib|opt|root|sys|dev)/?)(?:\s|$)",
        "рекурсивное удаление корня, дома или всего здесь",
        false,
    ),
    (
        "wipe_tools",
        r"\b(?:wipefs|shred)\b",
        "необратимое стирание",
        false,
    ),
];

fn defaults() -> Vec<GuardRule> {
    let make = |r: &(&str, &str, &str, bool)| GuardRule {
        name: r.0.to_owned(),
        pattern: r.1.to_owned(),
        reason: r.2.to_owned(),
        warn: r.3,
    };
    RULES.iter().map(make).collect()
}

impl Default for Guard {
    fn default() -> Self {
        Self {
            enabled: true,
            strict: true,
            check_typed: true,
            rules: defaults(),
            disabled: Vec::new(),
            allow: Vec::new(),
            prompt: " Опасная вставка ({reason}): Enter — вставить · Пробел — в одну строку · Esc — отмена ".to_owned(),
            prompt_strict: " Опасная команда ({reason}): y — вставить · Esc — отмена ".to_owned(),
            prompt_run: " Рискованная команда ({reason}): Enter — выполнить · Esc — отмена ".to_owned(),
            prompt_run_strict: " Опасная команда ({reason}): y — выполнить · Esc — отмена ".to_owned(),
        }
    }
}

impl Guard {
    /// Действующие правила без отключённых.
    pub fn active(&self) -> impl Iterator<Item = &GuardRule> {
        self.rules
            .iter()
            .filter(|r| !self.disabled.contains(&r.name))
    }
}

fn check(pattern: &str, owner: &str) -> Result<(), ConfigError> {
    Regex::new(pattern)
        .map(drop)
        .map_err(|e| ConfigError::new(&format!("paste_guard.{owner}"), &e.to_string()))
}

fn parse_rule(entry: &Table) -> Result<GuardRule, ConfigError> {
    let name: String = entry.get("name")?;
    let pattern: String = entry.get("pattern")?;
    check(&pattern, &name)?;
    let reason = entry
        .get::<Option<String>>("reason")?
        .unwrap_or_else(|| name.clone());
    let level = entry.get::<Option<String>>("level")?;
    match level.as_deref() {
        None | Some("strict" | "warn") => {}
        Some(other) => {
            return Err(ConfigError::new(
                &format!("paste_guard.{name}.level"),
                other,
            ));
        }
    }
    Ok(GuardRule {
        name,
        pattern,
        reason,
        warn: level.as_deref() == Some("warn"),
    })
}

fn flag(table: &Table, key: &str, target: &mut bool) -> Result<(), ConfigError> {
    if let Some(value) = table.get::<Option<bool>>(key)? {
        *target = value;
    }
    Ok(())
}

// своё правило с тем же именем заменяет встроенное
fn merge(table: &Table, guard: &mut Guard) -> Result<(), ConfigError> {
    let Some(list) = table.get::<Option<Vec<Table>>>("rules")? else {
        return Ok(());
    };
    for entry in &list {
        let new = parse_rule(entry)?;
        guard.rules.retain(|r| r.name != new.name);
        guard.rules.push(new);
    }
    guard.rules.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(())
}

fn allow(table: &Table, guard: &mut Guard) -> Result<(), ConfigError> {
    if let Some(patterns) = table.get::<Option<Vec<String>>>("allow")? {
        patterns.iter().try_for_each(|p| check(p, "allow"))?;
        guard.allow = patterns;
    }
    Ok(())
}

fn prompts(table: &Table, guard: &mut Guard) -> Result<(), ConfigError> {
    let fields = [
        ("prompt", &mut guard.prompt),
        ("prompt_strict", &mut guard.prompt_strict),
        ("prompt_run", &mut guard.prompt_run),
        ("prompt_run_strict", &mut guard.prompt_run_strict),
    ];
    for (key, target) in fields {
        if let Some(text) = table.get::<Option<String>>(key)? {
            *target = text;
        }
    }
    Ok(())
}

pub(crate) fn apply(table: &Table, guard: &mut Guard) -> Result<(), ConfigError> {
    flag(table, "enabled", &mut guard.enabled)?;
    flag(table, "strict", &mut guard.strict)?;
    flag(table, "check_typed", &mut guard.check_typed)?;
    merge(table, guard)?;
    allow(table, guard)?;
    if let Some(names) = table.get::<Option<Vec<String>>>("disabled")? {
        guard.disabled = names;
    }
    prompts(table, guard)
}

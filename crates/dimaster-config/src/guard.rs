//! Таблица `paste_guard`: правила, по которым вставка опасной команды
//! требует подтверждения. Шаблоны — регулярные выражения (синтаксис `regex`).

use mlua::Table;
use regex::Regex;

use crate::ConfigError;

/// Правило: по имени его можно заменить или отключить.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardRule {
    pub name: String,
    pub pattern: String,
    /// Что показывается человеку: «зачем это опасно».
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guard {
    pub enabled: bool,
    /// Строгое подтверждение: только `y`, `Enter` вставку не подтверждает.
    pub strict: bool,
    pub rules: Vec<GuardRule>,
    /// Имена встроенных правил, которые не действуют.
    pub disabled: Vec<String>,
    /// Подсказки внизу окна; `{reason}` — причина.
    pub prompt: String,
    pub prompt_strict: String,
}

fn rule(name: &str, pattern: &str, reason: &str) -> GuardRule {
    GuardRule {
        name: name.to_owned(),
        pattern: pattern.to_owned(),
        reason: reason.to_owned(),
    }
}

// имя, шаблон и причина; порядок как после чтения настроек
const RULES: [(&str, &str, &str); 11] = [
    (
        "chmod_root",
        r"\b(?:chmod|chown)\s+(?:-\S+\s+)*-R\b[^\n]*\s/(?:\s|$)",
        "рекурсивная смена прав от корня",
    ),
    (
        "dd_device",
        r"\bdd\b[^\n]*\bof=/dev/",
        "dd пишет прямо на устройство",
    ),
    (
        "drop_sql",
        r"(?i)\b(?:drop\s+(?:database|table)|truncate\s+table)\b",
        "удаление данных в SQL",
    ),
    ("fork_bomb", r":\(\)\s*\{\s*:\s*\|\s*:", "форк-бомба"),
    (
        "git_force",
        r"\bgit\s+push\b[^\n]*\s(?:--force\b|-f\b)",
        "принудительная отправка в git",
    ),
    (
        "git_reset_hard",
        r"\bgit\s+reset\s+--hard\b",
        "git reset --hard стирает правки",
    ),
    (
        "mkfs",
        r"\bmkfs(?:\.\w+)?\b",
        "создание файловой системы стирает диск",
    ),
    (
        "pipe_to_shell",
        r"\b(?:curl|wget)\b[^\n|]*\|\s*(?:sudo\s+)?(?:ba|z|da|fi)?sh\b",
        "скрипт из сети сразу в shell",
    ),
    (
        "redirect_device",
        r">\s*/dev/(?:sd|nvme|hd|vd)",
        "запись прямо на диск",
    ),
    (
        "rm_recursive",
        r"\brm\s+(?:-\S+\s+)*(?:-[A-Za-z]*[rR][A-Za-z]*|--recursive)\b",
        "рекурсивное удаление",
    ),
    (
        "wipe_tools",
        r"\b(?:wipefs|shred)\b",
        "необратимое стирание",
    ),
];

fn defaults() -> Vec<GuardRule> {
    RULES.iter().map(|r| rule(r.0, r.1, r.2)).collect()
}

impl Default for Guard {
    fn default() -> Self {
        Self {
            enabled: true,
            strict: true,
            rules: defaults(),
            disabled: Vec::new(),
            prompt: " Опасная вставка ({reason}): Enter — вставить · Пробел — в одну строку · Esc — отмена ".to_owned(),
            prompt_strict: " Опасная команда ({reason}): y — вставить · Esc — отмена ".to_owned(),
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

fn parse_rule(entry: &Table) -> Result<GuardRule, ConfigError> {
    let name: String = entry.get("name")?;
    let pattern: String = entry.get("pattern")?;
    Regex::new(&pattern)
        .map_err(|e| ConfigError::new(&format!("paste_guard.{name}"), &e.to_string()))?;
    let reason = entry
        .get::<Option<String>>("reason")?
        .unwrap_or_else(|| name.clone());
    Ok(GuardRule {
        name,
        pattern,
        reason,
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

pub(crate) fn apply(table: &Table, guard: &mut Guard) -> Result<(), ConfigError> {
    flag(table, "enabled", &mut guard.enabled)?;
    flag(table, "strict", &mut guard.strict)?;
    merge(table, guard)?;
    if let Some(names) = table.get::<Option<Vec<String>>>("disabled")? {
        guard.disabled = names;
    }
    for (key, target) in [
        ("prompt", &mut guard.prompt),
        ("prompt_strict", &mut guard.prompt_strict),
    ] {
        if let Some(text) = table.get::<Option<String>>(key)? {
            *target = text;
        }
    }
    Ok(())
}

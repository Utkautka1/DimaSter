//! Таблица `native`: удобства shell силами самого терминала.

use mlua::Table;

use crate::tuning::chords;
use crate::{Chord, ConfigError};

/// Поиск по истории, сокращения, алиасы и меню дополнения.
#[derive(Debug, Clone, PartialEq)]
pub struct Native {
    /// Включены ли встроенные удобства shell (`native`).
    pub enabled: bool,
    /// Стрелки листают команды, начинающиеся с набранного.
    pub history_search: bool,
    /// Искать и в истории самого shell, не только DimaSter.
    pub shell_history: bool,
    /// Клавиши шага назад по истории.
    pub history_back: Vec<Chord>,
    /// Клавиши шага вперёд по истории.
    pub history_forward: Vec<Chord>,
    /// Меню дополнения; чего оно не знает, достаётся shell.
    pub complete: bool,
    /// Клавиши вызова меню автодополнения.
    pub complete_keys: Vec<Chord>,
    /// Команды, аргументы которых дополняются файлами.
    pub path_commands: Vec<String>,
    /// Брать флаги из `man`.
    pub man_flags: bool,
    /// Брать флаги из дополнений `fish`, если он установлен.
    pub fish_flags: bool,
    /// Если иначе не нашлось, запускать программу с `--help`.
    pub help_flags: bool,
    /// Свои флаги: команда с подкомандами и список.
    pub flags: Vec<(String, Vec<String>)>,
    /// Разворачиваются пробелом после первого слова.
    pub abbreviations: Vec<(String, String)>,
    /// Алиасы shell, одинаковые для zsh, bash и fish.
    pub aliases: Vec<(String, String)>,
    /// Имя команды перехода по части имени папки; пустое — не заводить.
    pub jump: String,
}

impl Default for Native {
    fn default() -> Self {
        let commands = "cd ls ll cat bat less more head tail vim nvim nano micro code cp mv rm \
                        mkdir rmdir touch source open du stat file chmod chown";
        Self {
            enabled: true,
            history_search: true,
            shell_history: true,
            history_back: chords(&["up"]),
            history_forward: chords(&["down"]),
            complete: true,
            complete_keys: chords(&["tab"]),
            path_commands: commands.split_whitespace().map(str::to_owned).collect(),
            man_flags: true,
            fish_flags: true,
            help_flags: false,
            flags: Vec::new(),
            abbreviations: Vec::new(),
            aliases: Vec::new(),
            jump: "j".to_owned(),
        }
    }
}

fn set<T: mlua::FromLua>(table: &Table, key: &str, target: &mut T) -> mlua::Result<()> {
    if let Some(value) = table.get::<Option<T>>(key)? {
        *target = value;
    }
    Ok(())
}

fn keys(table: &Table, key: &str, target: &mut Vec<Chord>) -> mlua::Result<()> {
    if let Some(texts) = table.get::<Option<Vec<String>>>(key)? {
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        *target = chords(&texts);
    }
    Ok(())
}

// имя попадает в текст для shell, поэтому только безопасные знаки
fn valid(name: &str, value: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    !name.is_empty()
        && !name.starts_with('-')
        && name.chars().all(plain)
        && !value.chars().any(char::is_control)
}

fn words(table: &Table, key: &str, target: &mut Vec<(String, String)>) -> Result<(), ConfigError> {
    let Some(found) = table.get::<Option<Table>>(key)? else {
        return Ok(());
    };
    for pair in found.pairs::<String, String>() {
        let (name, value) = pair?;
        if !valid(&name, &value) {
            return Err(ConfigError::new(key, &name));
        }
        target.retain(|t| t.0 != name);
        target.push((name, value));
    }
    // порядок таблицы Lua случаен
    target.sort();
    Ok(())
}

fn lists(table: &Table, target: &mut Vec<(String, Vec<String>)>) -> mlua::Result<()> {
    let Some(found) = table.get::<Option<Table>>("flags")? else {
        return Ok(());
    };
    for pair in found.pairs::<String, Vec<String>>() {
        let (command, flags) = pair?;
        target.retain(|t| t.0 != command);
        target.push((command, flags));
    }
    target.sort();
    Ok(())
}

fn switches(table: &Table, native: &mut Native) -> mlua::Result<()> {
    set(table, "enabled", &mut native.enabled)?;
    set(table, "history_search", &mut native.history_search)?;
    set(table, "shell_history", &mut native.shell_history)?;
    set(table, "complete", &mut native.complete)?;
    set(table, "man_flags", &mut native.man_flags)?;
    set(table, "fish_flags", &mut native.fish_flags)?;
    set(table, "help_flags", &mut native.help_flags)?;
    lists(table, &mut native.flags)?;
    set(table, "path_commands", &mut native.path_commands)?;
    keys(table, "history_back", &mut native.history_back)?;
    keys(table, "history_forward", &mut native.history_forward)?;
    keys(table, "complete_keys", &mut native.complete_keys)
}

fn jump(table: &Table, native: &mut Native) -> Result<(), ConfigError> {
    if let Some(name) = table.get::<Option<String>>("jump")? {
        if !name.is_empty() && !valid(&name, "") {
            return Err(ConfigError::new("jump", &name));
        }
        native.jump = name;
    }
    Ok(())
}

pub(crate) fn apply(table: &Table, native: &mut Native) -> Result<(), ConfigError> {
    switches(table, native)?;
    jump(table, native)?;
    words(table, "abbreviations", &mut native.abbreviations)?;
    words(table, "aliases", &mut native.aliases)
}

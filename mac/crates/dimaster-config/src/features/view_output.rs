//! Таблица `view_output`: открыть вывод последней команды или выделение в
//! `dimaster view` одной клавишей.

use mlua::Table;

use crate::ConfigError;

/// Настройки открытия вывода команды или выделения в `dimaster view`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewOutput {
    /// Включить ли быстрое открытие вывода в просмотрщике.
    pub enabled: bool,
    /// Больше килобайт не открывается.
    pub max_kb: u64,
    /// Сколько временных файлов хранить; старые удаляются.
    pub keep: usize,
    /// Папка временных файлов; пустая — `~/.cache/dimaster/view`.
    pub temp_dir: String,
    /// Столбцы, выровненные пробелами, разделяются от стольких пробелов подряд.
    pub gap: usize,
    /// Текст, не похожий на таблицу, открывается по строкам, а не отклоняется.
    pub lines: bool,
    /// Плашка, когда открывать нечего.
    pub none_text: String,
}

impl Default for ViewOutput {
    fn default() -> Self {
        Self {
            enabled: true,
            max_kb: 4096,
            keep: 10,
            temp_dir: String::new(),
            gap: 2,
            lines: true,
            none_text: "Вывод не похож на таблицу или JSON".to_owned(),
        }
    }
}

fn set<T: mlua::FromLua>(table: &Table, key: &str, target: &mut T) -> Result<(), ConfigError> {
    if let Some(value) = table.get::<Option<T>>(key)? {
        *target = value;
    }
    Ok(())
}

pub(crate) fn apply(table: &Table, found: &mut ViewOutput) -> Result<(), ConfigError> {
    set(table, "enabled", &mut found.enabled)?;
    set(table, "max_kb", &mut found.max_kb)?;
    set(table, "keep", &mut found.keep)?;
    set(table, "temp_dir", &mut found.temp_dir)?;
    set(table, "gap", &mut found.gap)?;
    set(table, "lines", &mut found.lines)?;
    set(table, "none_text", &mut found.none_text)?;
    found.max_kb = found.max_kb.clamp(1, 65_536);
    found.keep = found.keep.min(1000);
    found.gap = found.gap.clamp(1, 16);
    Ok(())
}

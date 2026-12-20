//! Раскладка палитры команд: разделы с заголовками, скрытые и переименованные
//! пункты, пояснения и значки. Задаётся в `ui.palette`, всё необязательное.

use mlua::{Table, Value};

use crate::{Action, ConfigError};

/// Имя действия и значение.
pub type ByAction = Vec<(String, String)>;

/// Один пункт раздела: действие и то, чем его подписать.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteItem {
    /// Имя действия из `keys`: `copy`, `plugin:имя`, `send:текст`.
    pub action: String,
    /// Пользовательское название пункта.
    pub title: Option<String>,
    /// Короткое пояснение к действию.
    pub description: Option<String>,
    /// Значок пункта (символ или Nerd Font).
    pub icon: Option<String>,
}

/// Раздел палитры команд с заголовком и списком пунктов.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteSection {
    /// Заголовок раздела.
    pub title: String,
    /// Значок раздела.
    pub icon: Option<String>,
    /// Пункты раздела.
    pub items: Vec<PaletteItem>,
}

/// Полная раскладка палитры команд, заданная в `ui.palette`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteLayout {
    /// Упорядоченные разделы палитры.
    pub sections: Vec<PaletteSection>,
    /// Действия, которых в палитре нет.
    pub hide: Vec<String>,
    /// Свои названия по имени действия.
    pub titles: ByAction,
    /// Свои пояснения по имени действия.
    pub descriptions: ByAction,
    /// Свои значки по имени действия.
    pub icons: ByAction,
    /// Заголовок раздела для всего, что не попало в разделы; `None` — не показывать.
    pub rest: Option<String>,
    /// Показывать заголовки разделов.
    pub show_headers: bool,
    /// Показывать сочетания клавиш рядом с пунктами.
    pub show_keys: bool,
    /// Показывать пояснения к пунктам.
    pub show_descriptions: bool,
    /// Показывать значки пунктов и разделов.
    pub show_icons: bool,
}

fn item(action: &str) -> PaletteItem {
    PaletteItem {
        action: action.to_owned(),
        title: None,
        description: None,
        icon: None,
    }
}

impl Default for PaletteLayout {
    fn default() -> Self {
        Self {
            sections: super::defaults::sections(),
            // быстрый вход в контейнер есть по клавише; в палитре один пункт «Docker»
            hide: vec!["docker".to_owned()],
            titles: Vec::new(),
            descriptions: Vec::new(),
            icons: Vec::new(),
            rest: Some("Прочее".to_owned()),
            show_headers: true,
            show_keys: true,
            show_descriptions: true,
            show_icons: true,
        }
    }
}

fn text(table: &Table, key: &str) -> Result<Option<String>, ConfigError> {
    let value = table.get::<Option<String>>(key)?;
    match value
        .as_deref()
        .is_some_and(|v| v.chars().any(char::is_control))
    {
        true => Err(ConfigError::new(
            &format!("palette.{key}"),
            "управляющий знак",
        )),
        false => Ok(value),
    }
}

// пункт: строка `"copy"` или таблица `{ action = "copy", title = "…" }`
fn parse_item(value: Value) -> Result<PaletteItem, ConfigError> {
    let table = match value {
        Value::String(name) => return Ok(item(&name.to_str()?)),
        Value::Table(table) => table,
        _ => {
            return Err(ConfigError::new(
                "palette.items",
                "ожидалась строка или таблица",
            ));
        }
    };
    let action: String = table.get("action")?;
    if Action::parse(&action).is_none() {
        return Err(ConfigError::new("palette.action", &action));
    }
    Ok(PaletteItem {
        action,
        title: text(&table, "title")?,
        description: text(&table, "description")?,
        icon: text(&table, "icon")?,
    })
}

fn parse_section(table: &Table) -> Result<PaletteSection, ConfigError> {
    let items: Vec<Value> = table
        .get::<Option<Vec<Value>>>("items")?
        .unwrap_or_default();
    Ok(PaletteSection {
        title: text(table, "title")?.unwrap_or_default(),
        icon: text(table, "icon")?,
        items: items
            .into_iter()
            .map(parse_item)
            .collect::<Result<_, _>>()?,
    })
}

fn by_action(table: &Table, key: &str, target: &mut ByAction) -> Result<(), ConfigError> {
    let Some(map) = table.get::<Option<Table>>(key)? else {
        return Ok(());
    };
    for pair in map.pairs::<String, String>() {
        let (name, value) = pair?;
        if value.chars().any(char::is_control) {
            return Err(ConfigError::new(&format!("palette.{key}"), &name));
        }
        match target.iter_mut().find(|e| e.0 == name) {
            Some(entry) => entry.1 = value,
            None => target.push((name, value)),
        }
    }
    Ok(())
}

// `rest = false` убирает непопавшие пункты, строка — называет их раздел
fn rest(table: &Table, layout: &mut PaletteLayout) -> Result<(), ConfigError> {
    match table.get::<Value>("rest")? {
        Value::Boolean(false) => layout.rest = None,
        Value::String(title) => layout.rest = Some(title.to_str()?.to_string()),
        _ => {}
    }
    Ok(())
}

fn flag(table: &Table, key: &str, target: &mut bool) -> Result<(), ConfigError> {
    if let Some(value) = table.get::<Option<bool>>(key)? {
        *target = value;
    }
    Ok(())
}

pub(crate) fn apply(table: &Table, layout: &mut PaletteLayout) -> Result<(), ConfigError> {
    if let Some(list) = table.get::<Option<Vec<Table>>>("sections")? {
        layout.sections = list.iter().map(parse_section).collect::<Result<_, _>>()?;
    }
    if let Some(hidden) = table.get::<Option<Vec<String>>>("hide")? {
        layout.hide = hidden;
    }
    by_action(table, "titles", &mut layout.titles)?;
    by_action(table, "descriptions", &mut layout.descriptions)?;
    by_action(table, "icons", &mut layout.icons)?;
    rest(table, layout)?;
    flag(table, "show_headers", &mut layout.show_headers)?;
    flag(table, "show_keys", &mut layout.show_keys)?;
    flag(table, "show_descriptions", &mut layout.show_descriptions)?;
    flag(table, "show_icons", &mut layout.show_icons)
}

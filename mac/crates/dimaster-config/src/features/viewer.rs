//! Настройки `dimaster view` из `view.lua`.
//!
//! Lua остаётся живой, пока открыт просмотрщик: функции колонок и строки
//! состояния вызываются при отрисовке. Дальше этого модуля уходят только
//! готовые строки и цвета.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mlua::{Function, HookTriggers, Lua, Table, Value, VmState};

use crate::{ConfigError, config_dir, parse_color};

/// Цвет: номер палитры терминала или точный 0xRRGGBB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewColor {
    /// Номер цвета из палитры терминала (0..=255).
    Index(u8),
    /// Точный цвет в формате `0xRRGGBB`.
    Rgb(u32),
}

/// Как показывать одну колонку.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewColumn {
    /// Номер колонки в результате запроса.
    pub source: usize,
    /// Заголовок колонки.
    pub title: String,
    /// Точная ширина в знакоместах; `None` — по содержимому.
    pub width: Option<usize>,
    /// Выравнивать содержимое по правому краю.
    pub right: bool,
    /// Цвет текста колонки; `None` — по умолчанию.
    pub color: Option<ViewColor>,
}

/// Цвета частей экрана; `None` — начертание по умолчанию.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewColors {
    /// Цвет строки заголовков колонок.
    pub header: Option<ViewColor>,
    /// Основной цвет текста ячеек.
    pub text: Option<ViewColor>,
    /// Цвет фона выделенной строки.
    pub selected: Option<ViewColor>,
    /// Цвет текста выделенной строки.
    pub selected_text: Option<ViewColor>,
    /// Цвет строки состояния внизу.
    pub status: Option<ViewColor>,
    /// Цвет фона чётных строк («зебра»).
    pub zebra: Option<ViewColor>,
    /// Цвет номеров строк.
    pub numbers: Option<ViewColor>,
}

/// Общие настройки табличного просмотрщика `dimaster view`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewSettings {
    /// Включить ли просмотрщик.
    pub enabled: bool,
    /// Максимальная ширина одной колонки в символах.
    pub max_width: usize,
    /// Промежуток между колонками в пробелах.
    pub gap: usize,
    /// Подгонять ли ширину колонок под экран.
    pub fit: bool,
    /// Показывать ли строку заголовков колонок.
    pub header: bool,
    /// Показывать ли номера строк.
    pub row_numbers: bool,
    /// Принимать команды `dimaster view --send`.
    pub remote: bool,
    /// Шаг прокрутки страницы в строках; `None` — по высоте экрана.
    pub page_step: Option<usize>,
    /// Максимальная ширина карточки записи в символах; `None` — вся ширина экрана.
    pub preview_width: Option<usize>,
    /// Открывать ли карточку записи сразу в виде JSON.
    pub record_json: bool,
    /// Подсказка в строке состояния в режиме записи; `None` — встроенная.
    pub record_hint: Option<String>,
    /// Подсказка в строке состояния в режиме графика; `None` — встроенная.
    pub plot_hint: Option<String>,
    /// Применять ли поиск на каждую букву (`false` — только по Enter).
    pub live_search: bool,
    /// Учитывать ли регистр при нечётком поиске.
    pub search_case_sensitive: bool,
    /// Палитра цветов просмотрщика.
    pub colors: ViewColors,
    /// Клавиша и действие; `None` снимает назначение.
    pub keys: Vec<(String, Option<String>)>,
    /// Расширения, которые `Ctrl+клик` открывает таблицей.
    pub click: Vec<String>,
}

impl Default for ViewColors {
    fn default() -> Self {
        Self {
            header: Some(ViewColor::Index(4)),
            text: None,
            selected: None,
            selected_text: None,
            status: Some(ViewColor::Index(5)),
            zebra: None,
            numbers: Some(ViewColor::Index(8)),
        }
    }
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            max_width: 40,
            gap: 2,
            fit: false,
            header: true,
            row_numbers: false,
            remote: false,
            page_step: None,
            preview_width: None,
            record_json: false,
            record_hint: None,
            plot_hint: None,
            live_search: true,
            search_case_sensitive: false,
            colors: ViewColors::default(),
            keys: Vec::new(),
            click: CLICK.map(String::from).to_vec(),
        }
    }
}

// заведомо табличные расширения: README.md или main.sql сюда не входят
// "leveldb" — папки с такой базой, а не расширение
const CLICK: [&str; 18] = [
    "leveldb", "log", "csv", "tsv", "json", "jsonl", "parquet", "pqt", "arrow", "feather", "xlsx",
    "xls", "xlsm", "xlsb", "ods", "db", "sqlite", "sqlite3",
];

/// Загруженный `view.lua` вместе с его функциями.
#[derive(Default)]
pub struct Viewer {
    /// Прочитанные настройки отображения.
    pub settings: ViewSettings,
    script: Option<(Lua, Table, Rc<Cell<Instant>>)>,
}

const NAMES: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];

// "blue", "bright_blue", 0–255 или "#rrggbb"
fn color(value: &Value) -> Option<ViewColor> {
    if let Value::Integer(index) = value {
        return u8::try_from(*index).ok().map(ViewColor::Index);
    }
    let text = value.as_string()?.to_str().ok()?.to_string();
    let (base, name) = match text.strip_prefix("bright_") {
        Some(rest) => (8, rest),
        None => (0, text.as_str()),
    };
    let named = NAMES.iter().position(|n| *n == name);
    match named {
        Some(index) => Some(ViewColor::Index(base + index as u8)),
        None => parse_color(&text).map(ViewColor::Rgb),
    }
}

fn colored(
    table: &Table,
    key: &str,
    default: Option<ViewColor>,
) -> mlua::Result<Option<ViewColor>> {
    match table.get::<Value>(key)? {
        Value::Nil => Ok(default),
        Value::Boolean(false) => Ok(None),
        value => color(&value)
            .map(Some)
            .ok_or_else(|| mlua::Error::runtime(format!("view.colors.{key}"))),
    }
}

fn colors(root: &Table, base: ViewColors) -> mlua::Result<ViewColors> {
    let Some(table) = root.get::<Option<Table>>("colors")? else {
        return Ok(base);
    };
    Ok(ViewColors {
        header: colored(&table, "header", base.header)?,
        text: colored(&table, "text", base.text)?,
        selected: colored(&table, "selected", base.selected)?,
        selected_text: colored(&table, "selected_text", base.selected_text)?,
        status: colored(&table, "status", base.status)?,
        zebra: colored(&table, "zebra", base.zebra)?,
        numbers: colored(&table, "numbers", base.numbers)?,
    })
}

fn keys(root: &Table) -> mlua::Result<Vec<(String, Option<String>)>> {
    let Some(table) = root.get::<Option<Table>>("keys")? else {
        return Ok(Vec::new());
    };
    let pairs = table.pairs::<String, Value>();
    pairs
        .map(|pair| {
            let (key, action) = pair?;
            let action = action.as_string().map(|s| s.to_string_lossy());
            Ok((key, action))
        })
        .collect()
}

fn read_bool(root: &Table, key: &str, default: bool) -> mlua::Result<bool> {
    Ok(root.get::<Option<bool>>(key)?.unwrap_or(default))
}

fn read_opt_size(root: &Table, key: &str) -> mlua::Result<Option<usize>> {
    Ok(root.get::<Option<usize>>(key)?.map(|v| v.max(1)))
}

fn read_opt_str(root: &Table, key: &str) -> mlua::Result<Option<String>> {
    root.get::<Option<String>>(key)
}

fn apply_behavior(root: &Table, view: &mut ViewSettings) -> mlua::Result<()> {
    view.page_step = read_opt_size(root, "page_step")?;
    view.preview_width = read_opt_size(root, "preview_width")?;
    view.record_json = read_bool(root, "record_json", view.record_json)?;
    view.record_hint = read_opt_str(root, "record_hint")?;
    view.plot_hint = read_opt_str(root, "plot_hint")?;
    view.live_search = read_bool(root, "live_search", view.live_search)?;
    view.search_case_sensitive =
        read_bool(root, "search_case_sensitive", view.search_case_sensitive)?;
    Ok(())
}

fn settings(root: &Table) -> mlua::Result<ViewSettings> {
    let base = ViewSettings::default();
    let max_width = root
        .get::<Option<usize>>("max_width")?
        .unwrap_or(base.max_width);
    let gap = root.get::<Option<usize>>("gap")?.unwrap_or(base.gap);
    let mut view = ViewSettings {
        enabled: read_bool(root, "enabled", base.enabled)?,
        max_width: max_width.max(1),
        gap: gap.min(16),
        fit: read_bool(root, "fit", base.fit)?,
        header: read_bool(root, "header", base.header)?,
        row_numbers: read_bool(root, "row_numbers", base.row_numbers)?,
        remote: read_bool(root, "remote", base.remote)?,
        colors: colors(root, base.colors)?,
        keys: keys(root)?,
        click: root
            .get::<Option<Vec<String>>>("click")?
            .unwrap_or(base.click),
        ..base
    };
    apply_behavior(root, &mut view)?;
    Ok(view)
}

// правила колонок: общие, а поверх них правила именно этой таблицы
fn rule_sets(root: &Table, table: &str) -> Vec<Table> {
    let own = root
        .get::<Table>("tables")
        .and_then(|t| t.get::<Table>(table))
        .and_then(|t| t.get::<Table>("columns"));
    own.into_iter()
        .chain(root.get::<Table>("columns"))
        .collect()
}

// первое заданное значение поля колонки
fn field<T: mlua::FromLua>(sets: &[Table], column: &str, key: &str) -> Option<T> {
    sets.iter().find_map(|set| {
        let rule = set.get::<Table>(column).ok()?;
        rule.get::<Option<T>>(key).ok().flatten()
    })
}

fn listed(sets: &[Table], key: &str) -> Vec<String> {
    let found = sets.iter().find_map(|s| s.get::<Vec<String>>(key).ok());
    found.unwrap_or_default()
}

fn column(sets: &[Table], source: usize, name: &str) -> ViewColumn {
    let align: Option<String> = field(sets, name, "align");
    let paint: Option<Value> = field(sets, name, "color");
    ViewColumn {
        source,
        title: field(sets, name, "title").unwrap_or_else(|| name.to_owned()),
        width: field(sets, name, "width"),
        right: align.as_deref() == Some("right"),
        color: paint.as_ref().and_then(color),
    }
}

// сначала перечисленные в `order`, остальные в порядке запроса
fn ordered(names: &[String], order: &[String], hidden: &[String]) -> Vec<usize> {
    let first = order
        .iter()
        .filter_map(|o| names.iter().position(|n| n == o));
    let mut found: Vec<usize> = first.collect();
    found.extend(
        (0..names.len())
            .filter(|&i| !found.contains(&i))
            .collect::<Vec<_>>(),
    );
    found.retain(|&i| !hidden.contains(&names[i]));
    found
}

fn record(lua: &Lua, row: &[(&str, String)]) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    for (name, value) in row {
        table.set(*name, value.as_str())?;
    }
    Ok(table)
}

impl Viewer {
    /// `tools/view.lua` или `view.lua` из каталога настроек; без файла — значения по умолчанию.
    pub fn load() -> Result<Self, ConfigError> {
        let path =
            config_dir().and_then(|d| crate::resolve_config_file(&d, "tools/view.lua", "view.lua"));
        match path {
            Some(path) => Self::read(&path),
            None => Ok(Self::default()),
        }
    }

    fn read(path: &Path) -> Result<Self, ConfigError> {
        let source = std::fs::read_to_string(path)
            .map_err(|e| ConfigError::new("view.lua", &e.to_string()))?;
        Self::parse(&source)
    }

    /// Разбирает текст `view.lua`.
    pub fn parse(source: &str) -> Result<Self, ConfigError> {
        let lua = Lua::new();
        let deadline = Rc::new(Cell::new(Instant::now() + Duration::from_millis(1000)));
        set_viewer_hook(&lua, deadline.clone())?;
        let root: Table = lua.load(source).set_name("view.lua").eval()?;
        Ok(Self {
            settings: settings(&root)?,
            script: Some((lua, root, deadline)),
        })
    }

    // таблица, которую вернул файл: из неё читают свои ключи надстройки
    pub(crate) fn root(&self) -> Option<&Table> {
        self.script.as_ref().map(|s| &s.1)
    }

    /// Видимые колонки таблицы по порядку.
    pub fn columns(&self, table: &str, names: &[String]) -> Vec<ViewColumn> {
        let sets = self.script.as_ref().map(|s| rule_sets(&s.1, table));
        let sets = sets.unwrap_or_default();
        let found = ordered(names, &listed(&sets, "order"), &listed(&sets, "hidden"));
        let built = found.into_iter().map(|i| column(&sets, i, &names[i]));
        built.collect()
    }

    /// Ответ функции `format` колонки: текст и, возможно, цвет.
    pub fn cell(
        &self,
        table: &str,
        name: &str,
        value: &str,
        row: &[(&str, String)],
    ) -> Option<Result<(String, Option<ViewColor>), String>> {
        let (lua, root, deadline) = self.script.as_ref()?;
        let format: Function = field(&rule_sets(root, table), name, "format")?;
        deadline.set(Instant::now() + Duration::from_millis(100));
        let called =
            record(lua, row).and_then(|row| format.call::<(Option<String>, Value)>((value, row)));
        Some(match called {
            Ok((text, paint)) => Ok((text.unwrap_or_else(|| value.to_owned()), color(&paint))),
            Err(e) => Err(e.to_string()),
        })
    }

    /// Своя строка состояния из функции `status`.
    pub fn status(&self, info: &[(&str, String)]) -> Option<Result<String, String>> {
        let (lua, root, deadline) = self.script.as_ref()?;
        let format = root.get::<Function>("status").ok()?;
        deadline.set(Instant::now() + Duration::from_millis(100));
        let called = record(lua, info).and_then(|i| format.call::<String>(i));
        Some(called.map_err(|e| e.to_string()))
    }
}

fn set_viewer_hook(lua: &Lua, deadline: Rc<Cell<Instant>>) -> mlua::Result<()> {
    let triggers = HookTriggers {
        every_nth_instruction: Some(10_000),
        ..HookTriggers::default()
    };
    lua.set_global_hook(triggers, move |_, _| {
        if Instant::now() > deadline.get() {
            return Err(mlua::Error::runtime("view.lua timeout"));
        }
        Ok(VmState::Continue)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = r##"return {
      gap = 1, colors = { header = "#ff0000", status = false },
      keys = { x = "quit", j = false },
      columns = { order = { "c" }, hidden = { "b" }, a = { title = "A", width = 5 } },
      tables = { t = { columns = { a = { align = "right",
        format = function(v, row) return v .. row.c, "bright_red" end } } } },
      status = function(info) return "row " .. info.row end,
    }"##;

    #[test]
    fn script_shapes_columns_cells_and_status() {
        let viewer = Viewer::parse(SCRIPT).expect("view.lua");
        assert_eq!(viewer.settings.gap, 1);
        assert_eq!(viewer.settings.colors.status, None);
        let names = ["a", "b", "c"].map(String::from);
        let columns = viewer.columns("t", &names);
        assert_eq!(columns.iter().map(|c| c.source).collect::<Vec<_>>(), [2, 0]);
        assert_eq!((columns[1].title.as_str(), columns[1].right), ("A", true));
        let row = [("c", "!".to_owned())];
        let cell = viewer.cell("t", "a", "1", &row).expect("функция");
        assert_eq!(cell, Ok(("1!".into(), Some(ViewColor::Index(9)))));
        assert!(viewer.cell("other", "a", "1", &row).is_none());
        let status = viewer.status(&[("row", "3".to_owned())]);
        assert_eq!(status, Some(Ok("row 3".into())));
    }

    #[test]
    fn wrong_color_is_an_error() {
        assert!(Viewer::parse("return { colors = { header = 'pink' } }").is_err());
    }

    #[test]
    fn behavior_settings_parse_and_clamp() {
        let script = r#"return {
            page_step = 0,
            preview_width = 50,
            record_json = true,
            record_hint = "custom record",
            plot_hint = "custom plot",
            live_search = false,
            search_case_sensitive = true,
        }"#;
        let s = Viewer::parse(script).expect("view.lua").settings;
        assert_eq!(s.page_step, Some(1));
        assert_eq!(s.preview_width, Some(50));
        assert!(s.record_json);
        assert_eq!(s.record_hint.as_deref(), Some("custom record"));
        assert_eq!(s.plot_hint.as_deref(), Some("custom plot"));
        assert!(!s.live_search);
        assert!(s.search_case_sensitive);
    }
}

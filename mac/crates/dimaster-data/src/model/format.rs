//! Определение формата и разбор текста в таблицы.

use std::path::Path;

use crate::{DataError, Table, Value, columnar, delimited, excel, fwf, json, logfmt, markup};

/// Поддерживаемые форматы входных файлов.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Значения, разделённые запятой (или пользовательским разделителем).
    Csv,
    /// Значения, разделённые табуляцией.
    Tsv,
    /// Массив или объект JSON.
    Json,
    /// JSON Lines (по объекту на строку).
    Jsonl,
    /// Колонки фиксированной ширины.
    Fwf,
    /// Пары `ключ=значение` в формате logfmt.
    Logfmt,
    /// HTML-таблицы.
    Html,
    /// Таблицы Markdown.
    Markdown,
    /// База данных SQLite.
    Sqlite,
    /// Колоночный формат Apache Parquet.
    Parquet,
    /// Arrow IPC: файл или поток.
    Arrow,
    /// xlsx, xls, xlsm, xlsb и ods; по таблице на лист.
    Excel,
    /// Обычный журнал: каждая строка — запись в колонке `line`.
    Log,
    /// Дамп с командами SQL.
    Sql,
}

impl Format {
    /// По имени из `-f` или по расширению.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "csv" => Self::Csv,
            "tsv" => Self::Tsv,
            "json" => Self::Json,
            "jsonl" | "ndjson" => Self::Jsonl,
            "fwf" => Self::Fwf,
            "logfmt" => Self::Logfmt,
            "html" | "htm" => Self::Html,
            "md" | "markdown" => Self::Markdown,
            "db" | "sqlite" | "sqlite3" => Self::Sqlite,
            "sql" => Self::Sql,
            "log" | "txt" => Self::Log,
            "parquet" | "pqt" => Self::Parquet,
            "arrow" | "feather" | "ipc" => Self::Arrow,
            "excel" | "xlsx" | "xls" | "xlsm" | "xlsb" | "ods" => Self::Excel,
            _ => return None,
        })
    }

    /// Определяет формат по расширению файла.
    pub fn of(path: &Path) -> Option<Self> {
        Self::named(path.extension()?.to_str()?)
    }
}

/// Уточнения из командной строки.
#[derive(Debug, Clone)]
pub struct Options {
    /// Явно заданный формат вместо автоопределения по расширению.
    pub format: Option<Format>,
    /// Разделитель CSV; без него `,` или табуляция по формату.
    pub separator: Option<u8>,
    /// `true`, если первая строка содержит данные, а не заголовки колонок.
    pub no_header: bool,
    /// Имя таблицы по умолчанию, если у файла нет базового имени.
    pub default_table_name: String,
    /// Имя колонки для строк формата [`Format::Log`].
    pub default_log_column: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            format: None,
            separator: None,
            no_header: false,
            default_table_name: "data".to_owned(),
            default_log_column: "line".to_owned(),
        }
    }
}

// строки как есть: без угадывания чисел и разбора кавычек
fn lines(text: &str, column: &str) -> Table {
    let row = |line: &str| vec![Value::Text(line.to_owned())];
    Table::new(vec![column.to_owned()], text.lines().map(row).collect())
}

// лист или пустое имя — тогда таблицу назовут по файлу
fn text_tables(format: Format, text: &str, options: &Options) -> Result<Vec<Table>, DataError> {
    let text = text.trim_start_matches('\u{feff}');
    let header = !options.no_header;
    let comma = if format == Format::Tsv { b'\t' } else { b',' };
    let separator = options.separator.unwrap_or(comma);
    Ok(match format {
        Format::Csv | Format::Tsv => vec![delimited::parse(text, separator, header)?],
        Format::Json => vec![json::parse(text)?],
        Format::Jsonl => vec![json::parse_lines(text)?],
        Format::Fwf => vec![fwf::parse(text, header)],
        Format::Logfmt => vec![logfmt::parse(text)],
        Format::Html => markup::html(text),
        Format::Markdown => markup::markdown(text),
        Format::Log => vec![lines(text, &options.default_log_column)],
        _ => return Err(DataError::UnknownFormat),
    })
}

/// Таблицы из содержимого файла; базы и дампы SQL сюда не попадают.
pub(crate) fn parse(
    format: Format,
    bytes: &[u8],
    options: &Options,
) -> Result<Vec<Table>, DataError> {
    let tables = match format {
        Format::Parquet => vec![columnar::parquet(bytes)?],
        Format::Arrow => vec![columnar::arrow(bytes)?],
        Format::Excel => excel::parse(bytes, !options.no_header)?,
        text => text_tables(text, &String::from_utf8_lossy(bytes), options)?,
    };
    Ok(tables
        .into_iter()
        .filter(|t| !t.columns.is_empty())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_keeps_every_line() {
        let tables = parse(Format::Log, b"a \"b, c\n\n007\n", &Options::default()).expect("лог");
        let rows: Vec<String> = tables[0].rows.iter().map(|r| r[0].text()).collect();
        assert_eq!(tables[0].columns, ["line"]);
        assert_eq!(rows, ["a \"b, c", "", "007"]);
    }

    #[test]
    fn log_uses_custom_column_name() {
        let options = Options {
            default_log_column: "msg".to_owned(),
            ..Options::default()
        };
        let tables = parse(Format::Log, b"hello\n", &options).expect("лог");
        assert_eq!(tables[0].columns, ["msg"]);
        assert_eq!(options.default_table_name, "data");
    }
}

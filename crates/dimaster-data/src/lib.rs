//! Табличные файлы для `dimaster view`.
//!
//! Любой формат читается в [`Table`], а таблицы складываются в SQLite в
//! памяти. Так SQL и `JOIN` между разными файлами достаются без своего
//! движка запросов, а исходные файлы никогда не изменяются.

mod formats;
mod model;
mod storage;

pub(crate) use formats::{columnar, delimited, excel, fwf, json, logfmt, markup};
pub(crate) use model::{error, format, limit, rows, table};
pub(crate) use storage::{database, leveldb};

pub use database::Database;
pub use error::DataError;
pub use format::{Format, Options};
pub use leveldb::is_leveldb;
pub use limit::Limits;
pub use rows::Rows;
pub use table::{Table, Value};

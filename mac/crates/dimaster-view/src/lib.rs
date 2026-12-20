//! Просмотр таблиц в терминале: `dimaster view файл…`.
//!
//! Состояние ([`App`]) не знает о терминале: клавиши меняют его, а отрисовка
//! возвращает строки — поэтому всё поведение проверяется тестами. Цвета —
//! только 16 цветов ANSI, так что таблица одета в тему терминала.

mod data;
mod ui;

pub(crate) use data::{command, fuzzy, plot, remote, sheet};
pub(crate) use ui::{app, keys, render, terminal};

pub use app::App;
// из этого же собирается экран контейнеров
pub use keys::name as key_name;
pub use remote::send;
pub use render::{aligned, fitted, sgr};
pub use terminal::run;

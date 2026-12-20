//! Монитор системы и процессов: `dimaster top`.
//!
//! Только чтение `/proc` и `/sys`; единственное действия — сигналы и приоритет
//! выбранных процессов. Цвета по умолчанию — 16 цветов ANSI, то есть цвета скина.

mod collect;
mod ui;
#[cfg(test)]
mod tests;

pub(crate) use collect::{process, rows, system};
pub(crate) use ui::{actions, app, details, panels, render, terminal};

pub use app::App;
pub use terminal::run;

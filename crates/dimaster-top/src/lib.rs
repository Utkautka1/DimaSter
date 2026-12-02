//! Монитор системы и процессов: `dimaster top`.
//!
//! Только чтение `/proc` и `/sys`; единственное действия — сигналы и приоритет
//! выбранных процессов. Цвета по умолчанию — 16 цветов ANSI, то есть цвета скина.

mod actions;
mod app;
mod details;
mod keys;
mod panels;
mod process;
mod render;
mod rows;
mod system;
mod terminal;
#[cfg(test)]
mod tests;

pub use app::App;
pub use terminal::run;

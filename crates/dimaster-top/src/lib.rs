//! Монитор системы и процессов: `dimaster top`.
//!
//! Только чтение `/proc` и `/sys`; единственное действие — сигнал выбранному
//! процессу. Цвета по умолчанию — 16 цветов ANSI, то есть цвета скина.

mod app;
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

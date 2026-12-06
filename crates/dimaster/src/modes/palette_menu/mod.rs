//! Содержимое палитры команд: разделы, названия, пояснения, значки и клавиши.
//!
//! Сборка берёт раскладку из `ui.palette` (Lua), отрисовка превращает
//! отобранные записи в строки окна. Сам выбор и ввод — в `modes::palette`.

mod build;
mod describe;
mod entry;
mod lines;

pub(crate) use build::build;
pub(crate) use entry::Entry;
pub(crate) use lines::render;

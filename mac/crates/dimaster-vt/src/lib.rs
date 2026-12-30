//! Разбор потока байтов терминала в команды.
//!
//! Автомат повторяет модель Пола Уильямса для DEC-совместимых терминалов,
//! но с двумя отличиями: UTF-8 декодируется прямо здесь, а APC не
//! выбрасывается — через него работает графический протокол Kitty.
//! Парсер ничего не знает об экране: команды получает реализация [`Perform`].

mod parse;
mod sink;

pub(crate) use parse::{params, parser, strings, utf8};
pub(crate) use sink::perform;

pub use params::Params;
pub use parser::Parser;
pub use perform::{Perform, Sequence};

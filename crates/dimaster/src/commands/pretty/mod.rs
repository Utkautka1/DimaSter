//! `dimaster list` и `dimaster show`: список папки и чтение файла с цветом.
//! Чужое содержимое и имена выводятся без управляющих последовательностей.

pub(crate) mod diff;
pub(crate) mod list;
mod markup;
pub(crate) mod show;
mod syntax;

use dimaster_config::Files;

/// Убирает всё, чем текст мог бы управлять терминалом; табуляция остаётся.
pub(crate) fn clean(text: &str) -> String {
    text.chars()
        .filter(|&c| c == '\t' || !c.is_control())
        .collect()
}

pub(crate) fn lookup<'a>(pairs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    pairs.iter().find(|p| p.0 == name).map(|p| p.1.as_str())
}

/// Раскраска по имени из `files.styles`; без стиля или цвета текст как есть.
#[derive(Clone, Copy)]
pub(crate) struct Paint<'a> {
    pub(crate) files: &'a Files,
    pub(crate) colored: bool,
}

impl Paint<'_> {
    pub(crate) fn symbol(&self, name: &str) -> &str {
        lookup(&self.files.symbols, name).unwrap_or_default()
    }

    pub(crate) fn apply(&self, style: &str, text: &str) -> String {
        match lookup(&self.files.styles, style).filter(|s| self.colored && !s.is_empty()) {
            Some(code) => format!("\x1b[{code}m{text}\x1b[0m"),
            None => text.to_owned(),
        }
    }
}

/// Ширина окна; вне терминала — `fallback`.
pub(crate) fn width(fallback: usize) -> usize {
    // SAFETY: структура из нулей допустима
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    // SAFETY: ioctl заполняет переданную структуру или возвращает ошибку
    let status = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) };
    match status == 0 && size.ws_col > 0 {
        true => usize::from(size.ws_col),
        false => fallback,
    }
}

//! Truecolor ANSI-последовательности и обёртки нулевой ширины для оболочек.

use crate::context::ShellKind;

/// Разбирает цвет `#rrggbb` в `(r, g, b)`.
pub fn parse_hex(spec: &str) -> Option<(u8, u8, u8)> {
    let hex = spec.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

/// Оборачивает ANSI-код, чтобы shell корректно считал ширину строки.
pub fn wrap(seq: &str, shell: ShellKind) -> String {
    match shell {
        ShellKind::Zsh => format!("%{{{seq}%}}"),
        ShellKind::Bash => format!("\\[{seq}\\]"),
        ShellKind::Fish | ShellKind::Plain => seq.to_owned(),
    }
}

/// Код сброса всех атрибутов текста.
pub fn reset(shell: ShellKind) -> String {
    wrap("\x1b[0m", shell)
}

/// Код цвета переднего плана (24-bit RGB).
pub fn fg(spec: &str, shell: ShellKind) -> String {
    match parse_hex(spec) {
        Some((r, g, b)) => wrap(&format!("\x1b[38;2;{r};{g};{b}m"), shell),
        None => String::new(),
    }
}

/// Код цвета фона (24-bit RGB).
pub fn bg(spec: &str, shell: ShellKind) -> String {
    match parse_hex(spec) {
        Some((r, g, b)) => wrap(&format!("\x1b[48;2;{r};{g};{b}m"), shell),
        None => String::new(),
    }
}

/// Код жирного начертания.
pub fn bold(shell: ShellKind) -> String {
    wrap("\x1b[1m", shell)
}

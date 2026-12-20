//! Форматирование сегмента в виде Powerline-«пилюли» со скруглёнными краями.

use crate::config::ModuleStyle;
use crate::context::ShellKind;

use super::ansi;

/// Рисует текст внутри скруглённой пилюли по стилю модуля.
///
/// Если `text` пуст или модуль выключен, возвращает пустую строку.
pub fn render_pill(
    style: &ModuleStyle,
    text: &str,
    left_cap: &str,
    right_cap: &str,
    separator: &str,
    shell: ShellKind,
) -> String {
    if !style.enabled || text.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    out.push_str(&ansi::fg(&style.bg, shell));
    out.push_str(left_cap);
    out.push_str(&ansi::bg(&style.bg, shell));
    out.push_str(&ansi::fg(&style.fg, shell));
    if style.bold {
        out.push_str(&ansi::bold(shell));
    }
    out.push_str(&style.symbol);
    out.push_str(text);
    out.push_str(&ansi::reset(shell));
    out.push_str(&ansi::fg(&style.bg, shell));
    out.push_str(right_cap);
    out.push_str(&ansi::reset(shell));
    out.push_str(separator);
    out
}

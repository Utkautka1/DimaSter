//! Сборка итоговой строки приглашения по шаблону `format`.

pub mod ansi;
pub mod pill;

use crate::config::PromptConfig;
use crate::context::Context;
use crate::modules;

/// Собирает готовую ANSI-строку приглашения для заданного контекста и конфига.
///
/// При `cfg.enabled == false` возвращает пустую строку.
pub fn render_prompt(cfg: &PromptConfig, ctx: &Context) -> String {
    if !cfg.enabled {
        return String::new();
    }
    let mut out = String::new();
    push_break(&mut out, cfg.add_newline);
    let mut chars = cfg.format.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'n') {
            chars.next();
            push_break(&mut out, cfg.line_break);
        } else if ch == '\n' {
            push_break(&mut out, cfg.line_break);
        } else if ch == '$' {
            let name = read_token(&mut chars);
            out.push_str(&modules::render_module(&name, cfg, ctx));
        } else {
            out.push(ch);
        }
    }
    append_extra(&mut out, cfg);
    out
}

fn push_break(out: &mut String, enabled: bool) {
    if enabled {
        out.push('\n');
    }
}

fn read_token(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut name = String::new();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_alphanumeric() || c == '_' {
            name.push(c);
            chars.next();
        } else {
            break;
        }
    }
    name
}

fn append_extra(out: &mut String, cfg: &PromptConfig) {
    for seg in &cfg.extra_segments {
        out.push_str(seg);
    }
}

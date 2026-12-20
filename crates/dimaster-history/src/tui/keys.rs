//! Полный набор клавиатурных сочетаний в стиле Atuin.

use std::io::{self, Write};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::config::ListOrder;

use super::state::{App, InspectTab, Screen, Selection};

/// Применяет одно нажатие клавиши к состоянию `App`.
pub fn handle_key(app: &mut App<'_>, key: KeyEvent) {
    app.notice = None;
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    if ctrl && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('g')) {
        app.outcome = Some(Selection::Cancel);
        return;
    }
    match app.screen {
        Screen::Search => handle_search(app, key),
        Screen::Inspect => handle_inspect(app, key),
        Screen::Output => handle_output(app, key),
    }
}

fn handle_search(app: &mut App<'_>, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    if alt && handle_alt_search(app, key.code) {
        return;
    }
    if ctrl && handle_ctrl_search(app, key.code) {
        return;
    }
    handle_plain_search(app, key.code);
}

fn handle_plain_search(app: &mut App<'_>, code: KeyCode) {
    match code {
        KeyCode::Esc => app.outcome = Some(Selection::Cancel),
        KeyCode::Enter => select_entry(app, true),
        KeyCode::Tab => select_entry(app, false),
        KeyCode::Up => move_search(app, true, 1),
        KeyCode::Down => move_search(app, false, 1),
        KeyCode::PageUp => move_search(app, true, app.cfg.list_page_step),
        KeyCode::PageDown => move_search(app, false, app.cfg.list_page_step),
        KeyCode::Left if app.cfg.arrows_edit => select_entry(app, false),
        KeyCode::Right if app.cfg.arrows_edit => select_entry(app, false),
        KeyCode::Left => app.cursor = app.cursor.saturating_sub(1),
        KeyCode::Right => app.cursor = (app.cursor + 1).min(app.query.chars().count()),
        KeyCode::Home => app.cursor = 0,
        KeyCode::End => app.cursor = app.query.chars().count(),
        KeyCode::Backspace => app.backspace(),
        KeyCode::Delete => app.delete_forward(),
        KeyCode::Char(c) => app.insert_char(c),
        _ => {}
    }
}

fn handle_ctrl_search(app: &mut App<'_>, code: KeyCode) -> bool {
    match code {
        KeyCode::Char('p') => move_search(app, true, 1),
        KeyCode::Char('n') => move_search(app, false, 1),
        KeyCode::Char('a') => app.cursor = 0,
        KeyCode::Char('e') => app.cursor = app.query.chars().count(),
        KeyCode::Char('b') => app.cursor = app.cursor.saturating_sub(1),
        KeyCode::Char('f') => app.cursor = (app.cursor + 1).min(app.query.chars().count()),
        KeyCode::Char('w') => app.delete_prev_word(),
        KeyCode::Char('u') => app.kill_to_start(),
        KeyCode::Char('k') => app.kill_to_end(),
        KeyCode::Char('r') => cycle_filter(app),
        KeyCode::Char('s') => cycle_search_mode(app),
        KeyCode::Char('o') => open_inspect(app),
        KeyCode::Char('y') => copy_selected(app),
        KeyCode::Char('d') => app.delete_selected(),
        _ => return false,
    }
    true
}

fn handle_alt_search(app: &mut App<'_>, code: KeyCode) -> bool {
    match code {
        KeyCode::Backspace => {
            app.delete_prev_word();
            true
        }
        KeyCode::Char(c @ '1'..='9') => {
            let idx = usize::from(c as u8 - b'1');
            if let Some(entry) = app.entries.get(idx) {
                app.outcome = Some(Selection::Run(entry.command.clone()));
            }
            true
        }
        _ => false,
    }
}

fn handle_inspect(app: &mut App<'_>, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Esc => app.screen = Screen::Search,
        KeyCode::Char('o') if ctrl => app.screen = Screen::Search,
        KeyCode::Tab => select_inspect_edit(app),
        KeyCode::Enter if app.cfg.output_enabled => app.open_output(),
        KeyCode::Char('r') => switch_tab(app, InspectTab::Runs),
        KeyCode::Char('s') => switch_tab(app, InspectTab::Session),
        KeyCode::Char('t') => switch_tab(app, InspectTab::Stats),
        KeyCode::Char('y') if ctrl => copy_inspect(app),
        KeyCode::Char('d') if ctrl => app.delete_selected(),
        KeyCode::Char('p') if ctrl => move_inspect(app, true, 1),
        KeyCode::Char('n') if ctrl => move_inspect(app, false, 1),
        KeyCode::Up => move_inspect(app, true, 1),
        KeyCode::Down => move_inspect(app, false, 1),
        KeyCode::PageUp => move_inspect(app, true, app.cfg.list_page_step),
        KeyCode::PageDown => move_inspect(app, false, app.cfg.list_page_step),
        _ => {}
    }
}

fn handle_output(app: &mut App<'_>, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => app.screen = Screen::Inspect,
        KeyCode::Tab => select_inspect_edit(app),
        KeyCode::Up => app.output_scroll = app.output_scroll.saturating_sub(1),
        KeyCode::Down => scroll_output(app, 1),
        KeyCode::PageUp => {
            app.output_scroll = app.output_scroll.saturating_sub(app.cfg.output_page_step)
        }
        KeyCode::PageDown => scroll_output(app, app.cfg.output_page_step),
        KeyCode::Home => app.output_scroll = 0,
        KeyCode::End => app.output_scroll = app.output_lines.len().saturating_sub(1),
        _ => {}
    }
}

fn move_search(app: &mut App<'_>, up: bool, step: usize) {
    let max = app.entries.len().saturating_sub(1);
    let toward_older = match app.cfg.list_order {
        ListOrder::BottomUp => up,
        ListOrder::TopDown => !up,
    };
    app.selected = if toward_older {
        app.selected.saturating_add(step).min(max)
    } else {
        app.selected.saturating_sub(step)
    };
}

fn move_inspect(app: &mut App<'_>, up: bool, step: usize) {
    let max = app.inspect_entries.len().saturating_sub(1);
    app.inspect_selected = if up {
        app.inspect_selected.saturating_sub(step)
    } else {
        app.inspect_selected.saturating_add(step).min(max)
    };
}

fn scroll_output(app: &mut App<'_>, step: usize) {
    let max = app.output_lines.len().saturating_sub(1);
    app.output_scroll = app.output_scroll.saturating_add(step).min(max);
}

fn open_inspect(app: &mut App<'_>) {
    if app.cfg.inspect_enabled {
        app.screen = Screen::Inspect;
        app.refresh_inspect();
    }
}

fn cycle_filter(app: &mut App<'_>) {
    app.filter = app.filter.next();
    app.selected = 0;
    app.refresh_search();
}

fn cycle_search_mode(app: &mut App<'_>) {
    app.search_mode = app.search_mode.next();
    app.selected = 0;
    app.refresh_search();
}

fn select_entry(app: &mut App<'_>, execute: bool) {
    if let Some(entry) = app.current_entry() {
        let cmd = entry.command.clone();
        app.outcome = Some(if execute {
            Selection::Run(cmd)
        } else {
            Selection::Edit(cmd)
        });
    }
}

fn select_inspect_edit(app: &mut App<'_>) {
    if let Some(entry) = app.current_inspect() {
        app.outcome = Some(Selection::Edit(entry.command.clone()));
    }
}

fn switch_tab(app: &mut App<'_>, tab: InspectTab) {
    app.tab = tab;
    app.inspect_selected = 0;
    app.refresh_inspect();
}

fn copy_selected(app: &mut App<'_>) {
    if let Some(cmd) = app.current_entry().map(|e| e.command.clone()) {
        osc52_copy(&cmd);
        app.notice = Some(app.cfg.texts.copied_notice.clone());
    }
}

fn copy_inspect(app: &mut App<'_>) {
    if let Some(cmd) = app.current_inspect().map(|e| e.command.clone()) {
        osc52_copy(&cmd);
        app.notice = Some(app.cfg.texts.copied_notice.clone());
    }
}

fn osc52_copy(text: &str) {
    let encoded = base64_encode(text.as_bytes());
    let mut err = io::stderr();
    let _ = write!(err, "\x1b]52;c;{encoded}\x07");
    let _ = err.flush();
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

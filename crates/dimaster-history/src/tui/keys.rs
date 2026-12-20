//! Обработка клавиш для экранов `Search`, `Inspect` и `Output`.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::config::ListOrder;

use super::state::{App, InspectTab, Screen, Selection};

/// Применяет одно нажатие клавиши к состоянию `App`.
pub fn handle_key(app: &mut App<'_>, key: KeyEvent) {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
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
    match key.code {
        KeyCode::Esc => app.outcome = Some(Selection::Cancel),
        KeyCode::Enter => select_entry(app, true),
        KeyCode::Tab => select_entry(app, false),
        KeyCode::Up => move_search(app, true),
        KeyCode::Down => move_search(app, false),
        KeyCode::Char('o') if ctrl => open_inspect(app),
        KeyCode::Char('r') if ctrl => cycle_filter(app),
        KeyCode::Char('d') if ctrl => app.delete_selected(),
        KeyCode::Backspace => edit_query(app, None),
        KeyCode::Char(c) if !ctrl => edit_query(app, Some(c)),
        _ => {}
    }
}

fn move_search(app: &mut App<'_>, up: bool) {
    let max = app.entries.len().saturating_sub(1);
    let toward_older = match app.cfg.list_order {
        ListOrder::BottomUp => up,
        ListOrder::TopDown => !up,
    };
    app.selected = if toward_older {
        (app.selected + 1).min(max)
    } else {
        app.selected.saturating_sub(1)
    };
}

fn open_inspect(app: &mut App<'_>) {
    if !app.cfg.inspect_enabled {
        return;
    }
    app.screen = Screen::Inspect;
    app.refresh_inspect();
}

fn cycle_filter(app: &mut App<'_>) {
    app.filter = app.filter.next();
    app.refresh_search();
}

fn edit_query(app: &mut App<'_>, ch: Option<char>) {
    match ch {
        Some(c) => app.query.push(c),
        None => {
            app.query.pop();
        }
    }
    app.selected = 0;
    app.refresh_search();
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
        KeyCode::Char('d') if ctrl => app.delete_selected(),
        KeyCode::Up => app.inspect_selected = app.inspect_selected.saturating_sub(1),
        KeyCode::Down => {
            let max = app.inspect_entries.len().saturating_sub(1);
            app.inspect_selected = (app.inspect_selected + 1).min(max);
        }
        _ => {}
    }
}

fn handle_output(app: &mut App<'_>, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => app.screen = Screen::Inspect,
        KeyCode::Tab => select_inspect_edit(app),
        KeyCode::Up => app.output_scroll = app.output_scroll.saturating_sub(1),
        KeyCode::Down => {
            let max = app.output_lines.len().saturating_sub(1);
            app.output_scroll = (app.output_scroll + 1).min(max);
        }
        KeyCode::PageUp => app.output_scroll = app.output_scroll.saturating_sub(15),
        KeyCode::PageDown => {
            let max = app.output_lines.len().saturating_sub(1);
            app.output_scroll = (app.output_scroll + 15).min(max);
        }
        KeyCode::Home => app.output_scroll = 0,
        KeyCode::End => app.output_scroll = app.output_lines.len().saturating_sub(1),
        _ => {}
    }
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

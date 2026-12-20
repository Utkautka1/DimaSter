//! Отрисовка экранов `Search`, `Inspect` и `Output` в alternate screen.

use std::io::{self, Write};

use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Color, ResetColor, SetBackgroundColor, SetForegroundColor};
use crossterm::terminal::{Clear, ClearType};

use crate::config::ListOrder;
use crate::format;
use crate::store::HistoryEntry;

use super::state::{App, InspectTab, Screen};

/// Рисует текущий экран `App` в `out` на заданный размер терминала.
pub fn draw(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    queue!(out, Clear(ClearType::All), MoveTo(0, 0))?;
    match app.screen {
        Screen::Search => draw_search(out, app, cols, rows)?,
        Screen::Inspect => draw_inspect(out, app, cols, rows)?,
        Screen::Output => draw_output(out, app, cols, rows)?,
    }
    out.flush()
}

fn draw_search(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let accent = parse_color(&app.cfg.accent_fg);
    let muted = parse_color(&app.cfg.muted_fg);
    let title = format!("{}  |  history count: {}", app.cfg.title, app.total_count);
    let hints = "<esc>: exit, <tab>: edit, <enter>: run, <ctrl-o>: inspect, <ctrl-r>: filter";
    write_colored(out, &title, accent)?;
    queue!(out, MoveTo(0, 1))?;
    write_colored(out, hints, muted)?;

    let body_rows = usize::from(rows.saturating_sub(4));
    let start = app.selected.saturating_sub(body_rows.saturating_sub(1));
    let now = format::now_secs();
    let bottom_row = rows.saturating_sub(2);
    for (idx, entry) in app.entries.iter().skip(start).take(body_rows).enumerate() {
        let row = match app.cfg.list_order {
            ListOrder::BottomUp => bottom_row.saturating_sub(u16::try_from(idx).unwrap_or(0)),
            ListOrder::TopDown => u16::try_from(idx + 2).unwrap_or(2),
        };
        let is_sel = start + idx == app.selected;
        draw_search_row(out, app, entry, row, is_sel, cols, now)?;
    }
    let footer_row = rows.saturating_sub(1);
    queue!(out, MoveTo(0, footer_row))?;
    let bar = format!("[ {:^9} ] | {}", app.filter.label(), app.query);
    write_colored(out, &clip(&bar, cols), accent)
}

fn draw_search_row(
    out: &mut impl Write,
    app: &App<'_>,
    entry: &HistoryEntry,
    row: u16,
    selected: bool,
    cols: u16,
    now: i64,
) -> io::Result<()> {
    queue!(out, MoveTo(0, row))?;
    if selected {
        queue!(out, SetBackgroundColor(parse_color(&app.cfg.select_bg)))?;
    }
    let marker = if selected { "> " } else { "  " };
    let dur_col = if entry.exit_code == 0 {
        parse_color(&app.cfg.ok_fg)
    } else {
        parse_color(&app.cfg.err_fg)
    };
    write!(out, "{marker}")?;
    if app.cfg.show_duration {
        let dur = format!("{:>6} ", format::duration(entry.duration_ms));
        write_colored(out, &dur, dur_col)?;
    }
    if app.cfg.show_time {
        let age = format!("{:>8} ", format::relative_age(entry.timestamp, now));
        write_colored(out, &age, parse_color(&app.cfg.time_fg))?;
    }
    let avail = cols.saturating_sub(20);
    write!(out, "{}", clip(&entry.command, avail))?;
    queue!(out, ResetColor)
}

fn draw_inspect(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let accent = parse_color(&app.cfg.accent_fg);
    let muted = parse_color(&app.cfg.muted_fg);
    let tabs = format_tabs(app.tab);
    write_colored(out, &format!("Inspect  {tabs}"), accent)?;
    if let Some(sel) = app.current_entry() {
        queue!(out, MoveTo(0, 1))?;
        write_colored(out, &clip(&format!("cmd: {}", sel.command), cols), muted)?;
    }
    if app.tab == InspectTab::Stats {
        draw_stats(out, app, cols, rows)?;
    } else {
        draw_inspect_table(out, app, cols, rows)?;
    }
    draw_selected_box(out, app, cols, rows)
}

fn draw_inspect_table(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let header = "  Time                 Exit  Duration  User@Host       Directory";
    queue!(out, MoveTo(0, 3))?;
    write_colored(out, &clip(header, cols), parse_color(&app.cfg.time_fg))?;
    let body = usize::from(rows.saturating_sub(10));
    let start = app.inspect_selected.saturating_sub(body.saturating_sub(1));
    let sel_bg = parse_color(&app.cfg.select_bg);
    for (i, e) in app
        .inspect_entries
        .iter()
        .skip(start)
        .take(body)
        .enumerate()
    {
        let row = u16::try_from(i + 4).unwrap_or(4);
        draw_inspect_row(out, e, row, start + i == app.inspect_selected, sel_bg, cols)?;
    }
    Ok(())
}

fn draw_inspect_row(
    out: &mut impl Write,
    e: &HistoryEntry,
    row: u16,
    is_sel: bool,
    sel_bg: Color,
    cols: u16,
) -> io::Result<()> {
    queue!(out, MoveTo(0, row))?;
    if is_sel {
        queue!(out, SetBackgroundColor(sel_bg))?;
    }
    let line = format!(
        "{} {:<19} {:>4}  {:>8}  {:<15} {}",
        if is_sel { ">" } else { " " },
        format::timestamp(e.timestamp),
        e.exit_code,
        format::duration(e.duration_ms),
        clip(&e.hostname, 15),
        e.cwd,
    );
    write!(out, "{}", clip(&line, cols))?;
    queue!(out, ResetColor)
}

fn draw_stats(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let s = &app.stats;
    let rate = if s.total > 0 {
        (s.succeeded * 100) / s.total
    } else {
        0
    };
    let summary = format!(
        "Total: {}  |  Unique: {}  |  Success: {}%",
        s.total, s.unique_commands, rate
    );
    queue!(out, MoveTo(0, 3))?;
    write_colored(out, &summary, parse_color(&app.cfg.ok_fg))?;
    let max = usize::from(rows.saturating_sub(10));
    for (i, (cmd, count)) in s.top_commands.iter().take(max).enumerate() {
        let row = u16::try_from(i + 5).unwrap_or(5);
        queue!(out, MoveTo(0, row))?;
        let line = format!("  {count:>5}  {cmd}");
        write!(out, "{}", clip(&line, cols))?;
    }
    Ok(())
}

fn draw_selected_box(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let base = rows.saturating_sub(5);
    if let Some(e) = app.current_inspect() {
        let meta = format!(
            "When {}  Exit {}  Took {}  Host {}  Shell {}",
            format::timestamp(e.timestamp),
            e.exit_code,
            format::duration(e.duration_ms),
            e.hostname,
            e.shell,
        );
        queue!(out, MoveTo(0, base))?;
        write_colored(out, &clip(&meta, cols), parse_color(&app.cfg.time_fg))?;
        queue!(out, MoveTo(0, base + 1))?;
        write!(out, "{}", clip(&format!("Cwd  {}", e.cwd), cols))?;
    }
    let hint = "<enter>: output, <tab>: edit, <esc>: search, <r/s/t>: views, <ctrl-d>: delete";
    queue!(out, MoveTo(0, rows.saturating_sub(1)))?;
    write_colored(out, &clip(hint, cols), parse_color(&app.cfg.muted_fg))
}

fn draw_output(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let body = usize::from(rows.saturating_sub(3));
    let total = app.output_lines.len();
    for (i, line) in app
        .output_lines
        .iter()
        .skip(app.output_scroll)
        .take(body)
        .enumerate()
    {
        queue!(out, MoveTo(0, u16::try_from(i).unwrap_or(0)))?;
        write!(out, "{}", clip(line, cols))?;
    }
    let footer = format!(
        "<esc>: back, <up/down>: scroll, <pgup/pgdn>: page, <tab>: edit   {}-{}/{}",
        app.output_scroll + 1,
        (app.output_scroll + body).min(total),
        total
    );
    queue!(out, MoveTo(0, rows.saturating_sub(1)))?;
    write_colored(out, &clip(&footer, cols), parse_color(&app.cfg.muted_fg))
}

fn format_tabs(tab: InspectTab) -> String {
    let mark = |active: bool, label: &str| {
        if active {
            format!("[{label}]")
        } else {
            format!(" {label} ")
        }
    };
    format!(
        "{} | {} | {}",
        mark(tab == InspectTab::Runs, "r Runs"),
        mark(tab == InspectTab::Session, "s Session"),
        mark(tab == InspectTab::Stats, "t Stats"),
    )
}

fn write_colored(out: &mut impl Write, text: &str, fg: Color) -> io::Result<()> {
    queue!(out, SetForegroundColor(fg))?;
    write!(out, "{text}")?;
    queue!(out, ResetColor)
}

fn parse_color(hex: &str) -> Color {
    let h = hex.trim().strip_prefix('#').unwrap_or("");
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Color::Reset;
    }
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(200);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(200);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(200);
    Color::Rgb { r, g, b }
}

fn clip(text: &str, max_cols: u16) -> String {
    text.chars().take(usize::from(max_cols)).collect()
}

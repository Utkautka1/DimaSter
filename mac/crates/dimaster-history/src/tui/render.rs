//! Отрисовка экранов `Search`, `Inspect` и `Output` с рамками и нумерацией `1–9`.

use std::io::{self, Write};

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::queue;
use crossterm::style::{Color, ResetColor, SetBackgroundColor, SetForegroundColor};
use crossterm::terminal::{Clear, ClearType};

use crate::config::{BoxChars, ListOrder};
use crate::format;
use crate::store::HistoryEntry;

use super::state::{App, InspectTab, Screen};

/// Рисует текущий экран `App` в `out` на заданный размер терминала.
pub fn draw(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    queue!(out, Clear(ClearType::All), MoveTo(0, 0), Hide)?;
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
    let hints = app.cfg.texts.search_hint.as_str();
    write_colored(out, &clip(&title, cols), accent)?;
    queue!(out, MoveTo(0, 1))?;
    write_colored(out, &clip(hints, cols), muted)?;
    draw_search_list(out, app, cols, rows)?;
    draw_search_prompt(out, app, cols, rows)
}

fn draw_search_list(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let body = usize::from(rows.saturating_sub(4));
    let start = app.selected.saturating_sub(body.saturating_sub(1));
    let now = format::now_secs();
    let bottom = rows.saturating_sub(2);
    for (idx, entry) in app.entries.iter().skip(start).take(body).enumerate() {
        let abs = start + idx;
        let row = match app.cfg.list_order {
            ListOrder::BottomUp => bottom.saturating_sub(u16::try_from(idx).unwrap_or(0)),
            ListOrder::TopDown => u16::try_from(idx + 2).unwrap_or(2),
        };
        draw_search_row(out, app, entry, row, abs, cols, now)?;
    }
    Ok(())
}

fn draw_search_row(
    out: &mut impl Write,
    app: &App<'_>,
    entry: &HistoryEntry,
    row: u16,
    abs_idx: usize,
    cols: u16,
    now: i64,
) -> io::Result<()> {
    let selected = abs_idx == app.selected;
    queue!(out, MoveTo(0, row))?;
    if selected {
        queue!(out, SetBackgroundColor(parse_color(&app.cfg.select_bg)))?;
    }
    let gutter = format_gutter(selected, abs_idx, app.cfg.show_numbers);
    write_colored(out, &gutter, parse_color(&app.cfg.muted_fg))?;
    draw_row_meta(out, app, entry, now)?;
    write!(out, "{}", clip(&entry.command, cols.saturating_sub(20)))?;
    queue!(out, ResetColor)
}

fn format_gutter(selected: bool, abs_idx: usize, show_numbers: bool) -> String {
    if selected {
        "> ".to_owned()
    } else if show_numbers && abs_idx < 9 {
        format!("{} ", abs_idx + 1)
    } else {
        "  ".to_owned()
    }
}

fn draw_row_meta(
    out: &mut impl Write,
    app: &App<'_>,
    entry: &HistoryEntry,
    now: i64,
) -> io::Result<()> {
    if app.cfg.show_duration {
        let hex = if entry.exit_code == 0 {
            &app.cfg.ok_fg
        } else {
            &app.cfg.err_fg
        };
        let dur = format!("{:>6} ", format::duration(entry.duration_ms));
        write_colored(out, &dur, parse_color(hex))?;
    }
    if app.cfg.show_time {
        let age = format!("{:>8} ", format::relative_age(entry.timestamp, now));
        write_colored(out, &age, parse_color(&app.cfg.time_fg))?;
    }
    Ok(())
}

fn draw_search_prompt(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let row = rows.saturating_sub(1);
    let prefix = format!(
        "[ {:^9} | {:^6} ] ",
        app.filter.label(),
        app.search_mode.label()
    );
    let right = app.notice.as_deref().unwrap_or("");
    queue!(out, MoveTo(0, row))?;
    write_colored(out, &prefix, parse_color(&app.cfg.accent_fg))?;
    let max_q = usize::from(cols).saturating_sub(prefix.chars().count() + right.len() + 2);
    write!(
        out,
        "{}",
        clip(&app.query, u16::try_from(max_q).unwrap_or(0))
    )?;
    if !right.is_empty() {
        let rx = cols.saturating_sub(u16::try_from(right.chars().count()).unwrap_or(0));
        queue!(out, MoveTo(rx, row))?;
        write_colored(out, right, parse_color(&app.cfg.ok_fg))?;
    }
    let cx = u16::try_from(prefix.chars().count() + app.cursor)
        .unwrap_or(cols)
        .min(cols.saturating_sub(1));
    queue!(out, MoveTo(cx, row), Show)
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
    let table_bottom = rows.saturating_sub(6);
    draw_box(
        out,
        0,
        2,
        cols,
        table_bottom.saturating_sub(2),
        tab_title(app.tab),
        muted,
        &app.cfg.box_chars,
    )?;
    if app.tab == InspectTab::Stats {
        draw_stats(out, app, cols, rows)?;
    } else {
        draw_inspect_table(out, app, cols, table_bottom)?;
    }
    draw_selected_box(out, app, cols, rows)
}

fn draw_inspect_table(
    out: &mut impl Write,
    app: &App<'_>,
    cols: u16,
    bottom: u16,
) -> io::Result<()> {
    let inner_w = cols.saturating_sub(4);
    let header = "  Time                 Exit  Duration  User@Host       Directory";
    queue!(out, MoveTo(2, 3))?;
    write_colored(out, &clip(header, inner_w), parse_color(&app.cfg.time_fg))?;
    let body = usize::from(bottom.saturating_sub(5));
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
        draw_inspect_row(
            out,
            e,
            row,
            start + i == app.inspect_selected,
            sel_bg,
            inner_w,
        )?;
    }
    Ok(())
}

fn draw_inspect_row(
    out: &mut impl Write,
    e: &HistoryEntry,
    row: u16,
    is_sel: bool,
    sel_bg: Color,
    width: u16,
) -> io::Result<()> {
    queue!(out, MoveTo(2, row))?;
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
    write!(out, "{}", clip(&line, width))?;
    queue!(out, ResetColor)
}

fn draw_stats(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let s = &app.stats;
    let rate = s
        .succeeded
        .saturating_mul(100)
        .checked_div(s.total)
        .unwrap_or(0);
    let summary = format!(
        "Total: {}  |  Unique: {}  |  Success: {}%",
        s.total, s.unique_commands, rate
    );
    let w = cols.saturating_sub(4);
    queue!(out, MoveTo(2, 3))?;
    write_colored(out, &clip(&summary, w), parse_color(&app.cfg.ok_fg))?;
    let max = usize::from(rows.saturating_sub(11));
    for (i, (cmd, count)) in s.top_commands.iter().take(max).enumerate() {
        queue!(out, MoveTo(2, u16::try_from(i + 5).unwrap_or(5)))?;
        write!(out, "{}", clip(&format!("  {count:>5}  {cmd}"), w))?;
    }
    Ok(())
}

fn draw_selected_box(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let top = rows.saturating_sub(6);
    let w = cols.saturating_sub(4);
    let time_fg = parse_color(&app.cfg.time_fg);
    draw_box(
        out,
        0,
        top,
        cols,
        5,
        &app.cfg.texts.selected_title,
        time_fg,
        &app.cfg.box_chars,
    )?;
    if let Some(e) = app.current_inspect() {
        draw_selected_meta(out, e, top, w, time_fg)?;
    }
    queue!(out, MoveTo(0, rows.saturating_sub(1)))?;
    write_colored(
        out,
        &clip(&app.cfg.texts.inspect_hint, cols),
        parse_color(&app.cfg.muted_fg),
    )
}

fn draw_selected_meta(
    out: &mut impl Write,
    e: &HistoryEntry,
    top: u16,
    w: u16,
    fg: Color,
) -> io::Result<()> {
    let l1 = format!(
        "When {}  Exit {}  Took {}  Host {}  Shell {}",
        format::timestamp(e.timestamp),
        e.exit_code,
        format::duration(e.duration_ms),
        e.hostname,
        e.shell
    );
    queue!(out, MoveTo(2, top + 1))?;
    write_colored(out, &clip(&l1, w), fg)?;
    queue!(out, MoveTo(2, top + 2))?;
    write!(out, "{}", clip(&format!("Cwd  {}", e.cwd), w))
}

fn draw_output(out: &mut impl Write, app: &App<'_>, cols: u16, rows: u16) -> io::Result<()> {
    let h = rows.saturating_sub(1);
    let muted = parse_color(&app.cfg.muted_fg);
    draw_box(
        out,
        0,
        0,
        cols,
        h,
        &app.cfg.texts.output_title,
        muted,
        &app.cfg.box_chars,
    )?;
    let body = usize::from(h.saturating_sub(2));
    draw_output_body(out, app, cols, body)?;
    let end = (app.output_scroll + body).min(app.output_lines.len());
    let footer = format!(
        "{}   {}-{}/{}",
        app.cfg.texts.output_hint,
        app.output_scroll + 1,
        end,
        app.output_lines.len()
    );
    queue!(out, MoveTo(0, rows.saturating_sub(1)))?;
    write_colored(out, &clip(&footer, cols), muted)
}

fn draw_output_body(out: &mut impl Write, app: &App<'_>, cols: u16, body: usize) -> io::Result<()> {
    let w = cols.saturating_sub(4);
    for (i, line) in app
        .output_lines
        .iter()
        .skip(app.output_scroll)
        .take(body)
        .enumerate()
    {
        queue!(out, MoveTo(2, u16::try_from(i + 1).unwrap_or(1)))?;
        write!(out, "{}", clip(line, w))?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn draw_box(
    out: &mut impl Write,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
    title: &str,
    fg: Color,
    ch: &BoxChars,
) -> io::Result<()> {
    if w < 4 || h < 2 {
        return Ok(());
    }
    let inner = usize::from(w.saturating_sub(2));
    let line = ch.horizontal.to_string();
    let label = format!("{} {title} ", ch.horizontal);
    let fill = inner.saturating_sub(label.chars().count());
    queue!(out, MoveTo(x, y), SetForegroundColor(fg))?;
    write!(
        out,
        "{}{label}{}{}",
        ch.top_left,
        line.repeat(fill),
        ch.top_right
    )?;
    draw_box_sides(out, x, y, w, h, ch.vertical)?;
    queue!(out, MoveTo(x, y + h - 1))?;
    write!(
        out,
        "{}{}{}",
        ch.bottom_left,
        line.repeat(inner),
        ch.bottom_right
    )?;
    queue!(out, ResetColor)
}

fn draw_box_sides(out: &mut impl Write, x: u16, y: u16, w: u16, h: u16, v: char) -> io::Result<()> {
    for row in (y + 1)..(y + h - 1) {
        queue!(out, MoveTo(x, row))?;
        write!(out, "{v}")?;
        queue!(out, MoveTo(x + w - 1, row))?;
        write!(out, "{v}")?;
    }
    Ok(())
}

fn tab_title(tab: InspectTab) -> &'static str {
    match tab {
        InspectTab::Runs => "Runs",
        InspectTab::Session => "Session",
        InspectTab::Stats => "Stats",
    }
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
        mark(tab == InspectTab::Stats, "t Stats")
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

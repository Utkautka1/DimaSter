//! Кадр целиком: панели, таблица процессов и строка подсказки. Всё чужое
//! проходит через `fitted` и не командует терминалом.

use dimaster_i18n::{t, tr};
use dimaster_view::fitted;

use crate::actions;
use crate::app::{App, Mode};
use crate::panels;
use crate::process::Process;
use crate::rows::Row;

pub(crate) fn paint(app: &App, name: &str, text: &str) -> String {
    let found = app.config.colors.iter().find(|c| c.0 == name);
    match found.filter(|c| !c.1.is_empty()) {
        Some(color) => format!("\x1b[{}m{text}\x1b[0m", color.1),
        None => text.to_owned(),
    }
}

/// Размер в двоичных единицах: `1.5G`.
pub(crate) fn human(bytes: u64) -> String {
    let units = ["B", "K", "M", "G", "T", "P"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < units.len() {
        value /= 1024.0;
        unit += 1;
    }
    let digits = usize::from(value < 10.0 && unit > 0);
    format!("{value:.digits$}{}", units[unit])
}

fn time(app: &App, ticks: u64) -> String {
    let seconds = ticks as f64 / app.ticks_per_second;
    format!("{}:{:05.2}", (seconds / 60.0) as u64, seconds % 60.0)
}

fn command(app: &App, p: &Process, depth: usize) -> String {
    match depth {
        0 => p.command.clone(),
        _ => format!(
            "{}{}{}",
            "  ".repeat(depth - 1),
            app.config.branch,
            p.command
        ),
    }
}

fn value(app: &App, p: &Process, column: &str, depth: usize) -> String {
    let total = app.system.memory.0.max(1) as f64;
    let user = || app.users.get(&p.user).cloned();
    match column {
        "pid" => p.pid.to_string(),
        "user" => user().unwrap_or_else(|| p.user.to_string()),
        "nice" => p.nice.to_string(),
        "threads" => p.threads.to_string(),
        "memory" => human(p.memory),
        "state" => p.state.to_string(),
        "cpu" => format!("{:.1}", p.cpu),
        "mem" => format!("{:.1}", p.memory as f64 * 100.0 / total),
        "time" => time(app, p.ticks),
        "command" => command(app, p, depth),
        _ => String::new(),
    }
}

// числа прижимаются вправо
fn cell(column: &str, text: &str, width: usize) -> String {
    let right = !matches!(column, "user" | "state" | "command");
    match right && text.chars().count() <= width {
        true => format!("{text:>width$}"),
        false => fitted(text, width),
    }
}

fn line(app: &App, width: usize, text: impl Fn(&str) -> String) -> String {
    let columns = &app.config.columns;
    // у команды — всё оставшееся
    let width_of = |c: &str| {
        if c == "command" {
            0
        } else {
            app.config.size(c)
        }
    };
    let fixed: usize = columns.iter().map(|c| width_of(c) + 1).sum();
    let cells: Vec<String> = columns
        .iter()
        .map(|column| {
            let own = match width_of(column) {
                0 => width.saturating_sub(fixed),
                own => own,
            };
            cell(column, &text(column), own)
        })
        .collect();
    fitted(&cells.join(" "), width)
}

fn row(app: &App, index: usize, (process, depth): Row, width: usize) -> String {
    let p = &app.processes[process];
    let info = app.proc_info(p);
    let text = line(app, width, |column| {
        let base = value(app, p, column, depth);
        app.lua
            .as_ref()
            .and_then(|l| l.format(&info, column, &base))
            .unwrap_or(base)
    });
    match (
        index == app.selected,
        app.tagged.contains(&(p.pid, p.started)),
    ) {
        (true, _) => paint(app, "selected", &text),
        (false, true) => paint(app, "tagged", &text),
        _ => app
            .lua
            .as_ref()
            .and_then(|l| l.row_style(&info))
            .map_or(text.clone(), |sgr| format!("\x1b[{sgr}m{text}\x1b[0m")),
    }
}

fn header(app: &App, width: usize) -> String {
    let direction = if app.flags.reverse {
        "ascending"
    } else {
        "descending"
    };
    let arrow = app.config.label(direction);
    let text = line(app, width, |column| match column == app.config.sort {
        true => format!("{}{arrow}", app.config.label(column)),
        false => app.config.label(column).to_owned(),
    });
    paint(app, "header", &text)
}

const HTOP_KEYS: [(&str, &str); 10] = [
    ("F1", "Помощь"),
    ("F2", "Настр"),
    ("F3", "Поиск"),
    ("F4", "Фильтр"),
    ("F5", "Дерево"),
    ("F6", "Сорт"),
    ("F7", "Nice-"),
    ("F8", "Nice+"),
    ("F9", "Убить"),
    ("F10", "Выход"),
];

fn htop_bar(app: &App, width: usize) -> String {
    let (mut out, mut used) = (String::new(), 0usize);
    for (k, raw) in HTOP_KEYS {
        let label = tr(raw);
        let cell_width = k.len() + label.chars().count() + 1;
        if used + cell_width > width {
            break;
        }
        out.push_str(&format!(
            "{k}{}",
            paint(app, "header", &format!("{label} "))
        ));
        used += cell_width;
    }
    if out.is_empty() {
        return paint(app, "message", &fitted("F9 Убить F10 Выход", width));
    }
    out
}

fn footer(app: &App, width: usize) -> String {
    let text = match &app.mode {
        Mode::Search => format!("/{}_", app.search),
        Mode::Filter => format!("filter: {}_", app.filter),
        Mode::Confirm(signal, targets) => {
            let pids: Vec<String> = targets.iter().map(|t| t.0.to_string()).collect();
            t!(
                "Отправить сигнал {signal} процессу {pid}? y/n",
                signal = signal,
                pid = pids.join(", ")
            )
        }
        Mode::Signals(_) => tr("Enter выбрать   Esc отмена"),
        Mode::Setup(_) => tr("Enter/Space переключить   Esc назад"),
        Mode::Sort(_) => tr("Enter применить   Esc отмена"),
        _ if !app.message.is_empty() => app.message.clone(),
        _ if app.flags.paused => tr("пауза"),
        _ if !app.filter.is_empty() => format!("filter: {}", app.filter),
        _ if !app.search.is_empty() => format!("/{}", app.search),
        _ => return htop_bar(app, width),
    };
    paint(app, "message", &fitted(&text, width))
}

fn setup_menu(app: &App, chosen: usize, width: usize) -> Vec<String> {
    let on = |flag: bool| if flag { "[x]" } else { "[ ]" };
    let rows = [
        format!("{} {}", on(app.config.tree), tr("Дерево процессов")),
        format!("{} {}", on(app.flags.threads), tr("Показывать потоки")),
        format!("{} {}", on(app.flags.own_only), tr("Только мои процессы")),
        format!(
            "{} {}",
            on(app.config.confirm),
            tr("Подтверждать отправку сигнала")
        ),
        format!(
            "    {}: {} мс",
            tr("Интервал обновления"),
            app.config.interval_ms
        ),
    ];
    rows.iter()
        .enumerate()
        .map(|(i, text)| match i == chosen {
            true => paint(app, "selected", &fitted(text, width)),
            false => fitted(text, width),
        })
        .collect()
}

fn sort_list(app: &App, chosen: usize, width: usize) -> Vec<String> {
    app.config
        .sorts
        .iter()
        .enumerate()
        .map(|(i, col)| {
            let mark = if *col == app.config.sort { "*" } else { " " };
            let text = fitted(&format!("{mark} {col}"), width);
            match i == chosen {
                true => paint(app, "selected", &text),
                false => text,
            }
        })
        .collect()
}

fn help(app: &App, width: usize) -> Vec<String> {
    let line = |(name, keys): &(String, Vec<String>)| {
        fitted(&format!("{name:<12} {}", keys.join(", ")), width)
    };
    app.config.keys.iter().map(line).collect()
}

fn signals(app: &App, chosen: usize, width: usize) -> Vec<String> {
    let line = |(index, name): (usize, &String)| {
        let number = actions::number(name).unwrap_or_default();
        let text = fitted(&format!("{number:>3}  SIG{name}"), width);
        match index == chosen {
            true => paint(app, "selected", &text),
            false => text,
        }
    };
    app.config.signals.iter().enumerate().map(line).collect()
}

fn table(app: &mut App, width: usize, height: usize) -> Vec<String> {
    let mut out = panels::lines(app, width);
    // под таблицу остаётся хотя бы три строки
    out.truncate(height.saturating_sub(5));
    app.page = height.saturating_sub(out.len() + 2).max(1);
    app.scroll = app
        .scroll
        .clamp((app.selected + 1).saturating_sub(app.page), app.selected);
    out.push(header(app, width));
    let shown = app.rows.iter().enumerate().skip(app.scroll).take(app.page);
    out.extend(shown.map(|(i, &r)| row(app, i, r, width)));
    out
}

pub(crate) fn frame(app: &mut App, width: usize, height: usize) -> Vec<String> {
    let mut out = match &app.mode {
        Mode::Help => help(app, width),
        Mode::Setup(chosen) => setup_menu(app, *chosen, width),
        Mode::Sort(chosen) => sort_list(app, *chosen, width),
        Mode::Signals(chosen) => signals(app, *chosen, width),
        Mode::Details(lines, at) => lines.iter().skip(*at).map(|l| fitted(l, width)).collect(),
        _ => table(app, width, height),
    };
    out.resize(height.saturating_sub(1), String::new());
    out.push(footer(app, width));
    out
}

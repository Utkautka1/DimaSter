//! Панели над таблицей: процессор, память, система, сеть и диски.

use dimaster_i18n::tr;
use dimaster_view::fitted;

use crate::app::App;
use crate::render::{human, paint};
use crate::system::CpuTicks;

fn share(now: CpuTicks, before: Option<&CpuTicks>) -> f64 {
    let before = before.copied().unwrap_or_default();
    let total = now.1.saturating_sub(before.1);
    match total {
        0 => 0.0,
        _ => now.0.saturating_sub(before.0) as f64 / total as f64,
    }
}

// `имя [||||   ] значение` ровно в `width` знакомест
fn meter(app: &App, name: &str, part: f64, value: &str, width: usize) -> String {
    let label_cols = value.chars().count() + 8;
    if width <= label_cols {
        return fitted(&format!("{name} {value}"), width);
    }
    let bar = width - label_cols;
    let filled = (part.clamp(0.0, 1.0) * bar as f64).round() as usize;
    let reached = |name: &str| part * 100.0 >= app.config.size(name) as f64;
    let color = match part {
        _ if reached("critical_percent") => "bar_high",
        _ if reached("warn_percent") => "bar_middle",
        _ => "bar_low",
    };
    let full = app.config.bar_full.repeat(filled);
    let empty = app.config.bar_empty.repeat(bar - filled);
    let name = paint(app, "label", &fitted(name, 4));
    format!("{name} [{}{empty}] {value}", paint(app, color, &full))
}

fn cores(app: &App, width: usize) -> Vec<String> {
    let count = app.system.cpus.len().saturating_sub(1);
    let columns = match app.config.cpu_columns {
        0 => (width / app.config.size("core_width").max(10)).max(1),
        chosen => chosen,
    };
    let cell = (width / columns).saturating_sub(2);
    let meters: Vec<String> = (0..count)
        .map(|n| {
            let part = share(app.system.cpus[n + 1], app.previous.cpus.get(n + 1));
            let mhz = app.system.mhz.get(n).copied().unwrap_or(0);
            let value = format!("{:>3.0}% {mhz:>4}MHz", part * 100.0);
            meter(app, &n.to_string(), part, &value, cell)
        })
        .collect();
    meters.chunks(columns).map(|row| row.join("  ")).collect()
}

fn cpu(app: &App, width: usize) -> Vec<String> {
    let total = app.system.cpus.first().copied().unwrap_or_default();
    let part = share(total, app.previous.cpus.first());
    let temperature = app.system.temperature;
    let degrees = temperature.map_or_else(String::new, |t| format!(" {t:.0}°C"));
    let value = format!("{:>3.0}%{degrees}", part * 100.0);
    let mut lines = cores(app, width);
    lines.push(meter(
        app,
        app.config.label("cpu_total"),
        part,
        &value,
        width,
    ));
    lines
}

fn usage(app: &App, name: &str, (total, used): (u64, u64), width: usize) -> String {
    let part = used as f64 / total.max(1) as f64;
    let value = format!("{:>5}/{}", human(used), human(total));
    meter(app, name, part, &value, width)
}

fn labelled(app: &App, name: &str, value: &str) -> String {
    format!("{} {value}", paint(app, "label", name))
}

fn system(app: &App) -> String {
    let s = &app.system;
    let (hours, minutes) = (s.uptime / 3600, s.uptime / 60 % 60);
    let battery = s.battery.map_or_else(String::new, |b| {
        format!("   {} {b}%", app.config.label("battery"))
    });
    let running = app.processes.iter().filter(|p| p.state == 'R').count();
    let threads: u64 = app.processes.iter().map(|p| p.threads).sum();
    let value = format!(
        "{}   {} {hours}:{minutes:02}   {} {} / {threads} / {running}{battery}",
        s.load,
        tr("работает"),
        tr("задач, потоков, активных"),
        app.processes.len()
    );
    labelled(app, app.config.label("load"), &value)
}

fn rates(app: &App, name: &str, now: (u64, u64), before: (u64, u64), marks: [&str; 2]) -> String {
    let seconds = app.elapsed.max(0.001);
    // до первого прироста показывать нечего
    let rate = |a: u64, b: u64| match b {
        0 => 0,
        _ => (a.saturating_sub(b) as f64 / seconds) as u64,
    };
    let value = format!(
        "{} {:>6}/s   {} {:>6}/s",
        marks[0],
        human(rate(now.0, before.0)),
        marks[1],
        human(rate(now.1, before.1))
    );
    labelled(app, &fitted(name, 4), &value)
}

fn disks(app: &App, width: usize) -> Vec<String> {
    let (now, before) = (&app.system, &app.previous);
    let marks = [app.config.label("read"), app.config.label("write")];
    let name = app.config.label("disk");
    vec![
        rates(app, name, now.disk_io, before.disk_io, marks),
        usage(app, app.config.label("root"), now.root, width),
    ]
}

fn panel(app: &App, name: &str, width: usize) -> Vec<String> {
    let (now, before) = (&app.system, &app.previous);
    let label = |key: &'static str| app.config.label(key);
    match name {
        "cpu" => cpu(app, width),
        "memory" => vec![
            usage(app, label("ram"), now.memory, width),
            usage(app, label("swap"), now.swap, width),
        ],
        "system" => vec![system(app)],
        "network" => {
            let marks = [label("down"), label("up")];
            vec![rates(app, label("net"), now.network, before.network, marks)]
        }
        "disks" => disks(app, width),
        _ => Vec::new(),
    }
}

pub(crate) fn lines(app: &App, width: usize) -> Vec<String> {
    let panels = app.config.panels.iter();
    panels.flat_map(|name| panel(app, name, width)).collect()
}

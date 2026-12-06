//! `show файл…`: JSON выравнивается, Markdown оформляется, код подсвечивается.
//! В трубу и файл содержимое идёт без изменений.

use std::io::{self, IsTerminal, Write};
use std::path::Path;

use dimaster_config::{Files, ToolsLua};
use dimaster_i18n::{tr, trf};

use super::{Paint, clean, markup, syntax};

fn read(files: &Files, path: &str) -> io::Result<Vec<u8>> {
    let meta = std::fs::metadata(path)?;
    // устройства и каналы читались бы бесконечно
    if !meta.is_file() {
        return Err(io::Error::other(tr("это не обычный файл")));
    }
    if meta.len() > files.show_max_kb.saturating_mul(1024) {
        let limit = files.show_max_kb.to_string();
        return Err(io::Error::other(trf(
            "файл больше {limit} КиБ",
            &[("limit", &limit)],
        )));
    }
    std::fs::read(path)
}

fn numbered(paint: Paint<'_>, text: &str, extension: &str) -> Vec<String> {
    let line = |(index, raw): (usize, &str)| {
        let body = syntax::line(paint, &clean(raw), extension);
        match paint.files.line_numbers {
            true => format!(
                "{} {body}",
                paint.apply(
                    "gutter",
                    &format!("{:>4} {}", index + 1, paint.symbol("gutter"))
                )
            ),
            false => body,
        }
    };
    text.lines().enumerate().map(line).collect()
}

// испорченный JSON показывается как есть
fn pretty_json(text: &str) -> String {
    let parsed = serde_json::from_str::<serde_json::Value>(text);
    let pretty = parsed.and_then(|value| serde_json::to_string_pretty(&value));
    pretty.unwrap_or_else(|_| text.to_owned())
}

fn render(paint: Paint<'_>, text: &str, extension: &str) -> Vec<String> {
    match extension {
        "md" | "markdown" => markup::render(paint, text),
        "json" => numbered(paint, &pretty_json(text), extension),
        _ => numbered(paint, text, extension),
    }
}

fn one(paint: Paint<'_>, path: &str, lua: Option<&ToolsLua>) -> io::Result<()> {
    let data = read(paint.files, path)?;
    if !paint.colored {
        return io::stdout().write_all(&data);
    }
    if data.contains(&0) {
        return Err(io::Error::other(tr("двоичный файл не показывается")));
    }
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();
    let mut out = io::stdout().lock();
    let lines = render(paint, &String::from_utf8_lossy(&data), &ext);
    for (idx, line) in lines.into_iter().enumerate() {
        let final_line = lua
            .and_then(|l| l.show_line(path, &ext, idx, &line))
            .unwrap_or(line);
        writeln!(out, "{final_line}")?;
    }
    Ok(())
}

pub(crate) fn run(files: &Files, paths: &[String]) -> io::Result<()> {
    let colored = io::stdout().is_terminal();
    let (paint, lua) = (Paint { files, colored }, ToolsLua::load_default());
    for path in paths {
        if colored && paths.len() > 1 {
            println!("{}", paint.apply("heading", &clean(path)));
        }
        match one(paint, path, lua.as_ref()) {
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Ok(()),
            done => done.map_err(|e| io::Error::other(format!("{path}: {e}")))?,
        }
    }
    Ok(())
}

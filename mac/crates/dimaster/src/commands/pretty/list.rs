//! Список папки со значками: папки первыми, колонками или подробно (`-l`).

use std::io::{self, IsTerminal};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use dimaster_config::{Files, ToolsLua};
use unicode_width::UnicodeWidthStr;

use super::{Paint, clean, lookup};

struct Entry {
    name: String,
    // directory, link, executable или пусто
    kind: &'static str,
    size: u64,
}

fn kind(meta: &std::fs::Metadata) -> &'static str {
    match meta {
        m if m.is_symlink() => "link",
        m if m.is_dir() => "directory",
        m if m.permissions().mode() & 0o111 != 0 => "executable",
        _ => "",
    }
}

fn entry(name: String, meta: &std::fs::Metadata) -> Entry {
    Entry {
        name,
        kind: kind(meta),
        size: meta.len(),
    }
}

fn read(path: &Path, hidden: bool) -> io::Result<Vec<Entry>> {
    let meta = path.symlink_metadata()?;
    if !path.is_dir() {
        return Ok(vec![entry(path.display().to_string(), &meta)]);
    }
    let mut found = Vec::new();
    for item in std::fs::read_dir(path)?.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        if !(hidden || !name.starts_with('.')) {
            continue;
        }
        if let Ok(meta) = item.path().symlink_metadata() {
            found.push(entry(name, &meta));
        }
    }
    found.sort_by_key(|e| (e.kind != "directory", e.name.to_lowercase()));
    Ok(found)
}

fn icon<'a>(files: &'a Files, entry: &Entry) -> &'a str {
    let extension = Path::new(&entry.name).extension().and_then(|e| e.to_str());
    let extension = extension.map(str::to_lowercase).unwrap_or_default();
    let found = match entry.kind {
        "directory" => lookup(&files.icons, "dir"),
        "link" => lookup(&files.icons, "link"),
        _ => lookup(&files.icons, &extension).or_else(|| lookup(&files.icons, "file")),
    };
    found.unwrap_or_default()
}

fn label(paint: Paint<'_>, entry: &Entry, lua: Option<&ToolsLua>) -> Option<(usize, String)> {
    let ext = Path::new(&entry.name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let hook = lua.map(|l| l.list_entry(&entry.name, entry.kind, entry.size, ext));
    if hook.as_ref().is_some_and(|h| h.skip) {
        return None;
    }
    let slash = if entry.kind == "directory" { "/" } else { "" };
    let name = format!("{}{slash}", clean(&entry.name).replace('\t', " "));
    let default_plain = format!("{} {name}", icon(paint.files, entry));
    let plain = hook
        .as_ref()
        .and_then(|h| h.label.clone())
        .unwrap_or(default_plain);
    let styled = match hook.and_then(|h| h.style) {
        Some(code) if paint.colored && !code.is_empty() => format!("\x1b[{code}m{plain}\x1b[0m"),
        _ => paint.apply(entry.kind, &plain),
    };
    Some((plain.width(), styled))
}

fn grid(cells: &[(usize, String)], width: usize, gap: &str) -> Vec<String> {
    let cell = cells.iter().map(|c| c.0).max().unwrap_or(0) + gap.width();
    let columns = (width / cell.max(1)).max(1);
    let rows = cells.len().div_ceil(columns);
    let line = |row: usize| {
        let items = cells.iter().skip(row).step_by(rows.max(1));
        let padded = items.map(|(w, text)| format!("{text}{}", " ".repeat(cell - w)));
        padded.collect::<String>().trim_end().to_owned()
    };
    (0..rows).map(line).collect()
}

fn lines(paint: Paint<'_>, found: &[Entry], long: bool, lua: Option<&ToolsLua>) -> Vec<String> {
    let items: Vec<_> = found
        .iter()
        .filter_map(|e| label(paint, e, lua).map(|c| (e, c)))
        .collect();
    if long {
        return items
            .into_iter()
            .map(|(entry, cell)| {
                let size = crate::commands::system_tools::human(entry.size);
                format!("{size:>6}  {}", cell.1)
            })
            .collect();
    }
    let cells: Vec<_> = items.into_iter().map(|(_, c)| c).collect();
    match paint.colored {
        true => grid(
            &cells,
            super::width(paint.files.fallback_width),
            paint.symbol("gap"),
        ),
        false => cells.into_iter().map(|c| c.1).collect(),
    }
}

fn parse_args(args: &[String]) -> io::Result<(String, Vec<&str>)> {
    let flags: String = args.iter().filter_map(|a| a.strip_prefix('-')).collect();
    if let Some(unknown) = flags.chars().find(|c| !matches!(c, 'a' | 'l')) {
        return Err(io::Error::other(format!("-{unknown}")));
    }
    let mut paths: Vec<&str> = args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(String::as_str)
        .collect();
    if paths.is_empty() {
        paths.push(".");
    }
    Ok((flags, paths))
}

/// `list [-a] [-l] [путь…]`.
pub(crate) fn run(files: &Files, args: &[String]) -> io::Result<()> {
    let (flags, paths) = parse_args(args)?;
    let colored = io::stdout().is_terminal();
    let (paint, lua) = (Paint { files, colored }, ToolsLua::load_default());
    for path in &paths {
        if paths.len() > 1 {
            println!("{path}:");
        }
        let found = read(Path::new(path), flags.contains('a'))
            .map_err(|e| io::Error::other(format!("{path}: {e}")))?;
        lines(paint, &found, flags.contains('l'), lua.as_ref())
            .iter()
            .for_each(|l| println!("{l}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_go_top_to_bottom_and_names_are_clean() {
        let cells: Vec<_> = ["a", "b", "c"].map(|n| (1, n.to_owned())).into();
        assert_eq!(grid(&cells, 6, "  "), ["a  c", "b"]);
        let files = Files::default();
        let paint = Paint {
            files: &files,
            colored: false,
        };
        let evil = Entry {
            name: "x\x1b[2J.rs".into(),
            kind: "",
            size: 0,
        };
        assert!(!label(paint, &evil, None).unwrap().1.contains('\x1b'));
    }
}

//! `dimaster find`, `search`, `tree`: имена файлов, текст в них и дерево папок.
//! Ссылки не проходятся, служебные папки из `files.skip` пропускаются.

use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use dimaster_config::{Files, ToolsLua};
use dimaster_i18n::tr;
use regex::Regex;

use crate::commands::pretty::{Paint, clean};

struct Item {
    path: PathBuf,
    depth: usize,
    directory: bool,
}

/// Вложенное в порядке дерева; `false` из `visit` останавливает обход.
fn should_skip(
    files: &Files,
    lua: Option<&ToolsLua>,
    entry: &std::fs::DirEntry,
    dir: bool,
) -> bool {
    let name = entry.file_name().to_string_lossy().into_owned();
    let hidden = !files.hidden && name.starts_with('.');
    let path = entry.path();
    hidden
        || (dir && files.skip.contains(&name))
        || lua.is_some_and(|l| l.explore_skip(&path.to_string_lossy(), dir))
}

fn walk(
    files: &Files,
    lua: Option<&ToolsLua>,
    root: &Path,
    depth: usize,
    visit: &mut impl FnMut(Item) -> bool,
) -> bool {
    let Ok(entries) = std::fs::read_dir(root) else {
        return true;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let directory = entry.file_type().is_ok_and(|t| t.is_dir());
        if should_skip(files, lua, &entry, directory) {
            continue;
        }
        let path = entry.path();
        let more = visit(Item {
            path: path.clone(),
            depth,
            directory,
        });
        if !more || (directory && depth < files.depth && !walk(files, lua, &path, depth + 1, visit))
        {
            return false;
        }
    }
    true
}

// без заглавных букв в запросе регистр не важен
fn pattern(text: &str) -> io::Result<Regex> {
    let insensitive = !text.chars().any(char::is_uppercase);
    regex::RegexBuilder::new(text)
        .case_insensitive(insensitive)
        .build()
        .map_err(io::Error::other)
}

fn shown(path: &Path) -> String {
    let path = path.strip_prefix(".").unwrap_or(path);
    clean(&path.display().to_string())
}

/// Пути, чьё имя подходит под шаблон.
fn names(files: &Files, lua: Option<&ToolsLua>, root: &Path, wanted: &Regex) -> Vec<String> {
    let mut found = Vec::new();
    walk(files, lua, root, 1, &mut |item| {
        let name = item.path.file_name().unwrap_or_default().to_string_lossy();
        if wanted.is_match(&name) {
            let slash = if item.directory { "/" } else { "" };
            found.push(format!("{}{slash}", shown(&item.path)));
        }
        found.len() < files.results
    });
    found
}

// текст небольшого обычного файла; двоичные пропускаются
fn text_of(files: &Files, path: &Path) -> Option<String> {
    let meta = path.symlink_metadata().ok()?;
    let fits = meta.is_file() && meta.len() <= files.show_max_kb.saturating_mul(1024);
    let data = fits.then(|| std::fs::read(path).ok()).flatten()?;
    (!data.contains(&0)).then(|| String::from_utf8_lossy(&data).into_owned())
}

fn matches_in(paint: Paint<'_>, path: &Path, wanted: &Regex, found: &mut Vec<String>) {
    let Some(text) = text_of(paint.files, path) else {
        return;
    };
    let name = paint.apply("heading", &shown(path));
    for (index, line) in text.lines().enumerate() {
        if found.len() >= paint.files.results {
            return;
        }
        let line = clean(line);
        let Some(hit) = wanted.find(&line) else {
            continue;
        };
        let number = paint.apply("gutter", &(index + 1).to_string());
        let marked = paint.apply("strong", hit.as_str());
        let (head, tail) = (&line[..hit.start()], &line[hit.end()..]);
        found.push(format!("{name}:{number}: {head}{marked}{tail}"));
    }
}

fn contents(paint: Paint<'_>, lua: Option<&ToolsLua>, root: &Path, wanted: &Regex) -> Vec<String> {
    let mut found = Vec::new();
    if root.is_file() {
        matches_in(paint, root, wanted, &mut found);
        return found;
    }
    walk(paint.files, lua, root, 1, &mut |item| {
        if !item.directory {
            matches_in(paint, &item.path, wanted, &mut found);
        }
        found.len() < paint.files.results
    });
    found
}

fn tree_lines(paint: Paint<'_>, lua: Option<&ToolsLua>, root: &Path) -> Vec<String> {
    let mut found = vec![paint.apply("directory", &clean(&root.display().to_string()))];
    walk(paint.files, lua, root, 1, &mut |item| {
        let name = item.path.file_name().unwrap_or_default().to_string_lossy();
        let name = match item.directory {
            true => paint.apply("directory", &format!("{}/", clean(&name))),
            false => clean(&name),
        };
        let indent = paint.symbol("indent").repeat(item.depth - 1);
        let indent = paint.apply("gutter", &indent);
        found.push(format!("{indent}{}{name}", paint.symbol("branch")));
        found.len() <= paint.files.results
    });
    found
}

fn print(lines: &[String], limit: usize) -> io::Result<()> {
    let mut out = io::stdout().lock();
    let written = lines.iter().try_for_each(|l| writeln!(out, "{l}"));
    if lines.len() >= limit {
        eprintln!("{}", tr("показаны не все результаты"));
    }
    match written {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

/// `find шаблон [папка]`, `search шаблон [где]`, `tree [папка]`.
pub(crate) fn run(files: &Files, command: &str, args: &[String]) -> io::Result<()> {
    let colored = io::stdout().is_terminal();
    let (paint, lua) = (Paint { files, colored }, ToolsLua::load_default());
    let place = |index: usize| Path::new(args.get(index).map_or(".", String::as_str));
    let lines = match (command, args.first()) {
        ("tree", _) => tree_lines(paint, lua.as_ref(), place(0)),
        ("find", Some(text)) => names(files, lua.as_ref(), place(1), &pattern(text)?),
        ("search", Some(text)) => contents(paint, lua.as_ref(), place(1), &pattern(text)?),
        _ => return Err(io::Error::other(tr("нужно указать, что искать"))),
    };
    print(&lines, files.results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_names_and_text_skipping_service_folders() {
        let root = std::env::temp_dir().join(format!("dimaster-explore-{}", std::process::id()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("target")).unwrap();
        std::fs::write(root.join("src/Main.rs"), "one\nTwo words\n").unwrap();
        std::fs::write(root.join("target/main.o"), "two").unwrap();
        let files = Files::default();
        let paint = Paint {
            files: &files,
            colored: false,
        };
        let found = names(&files, None, &root, &pattern("main").unwrap());
        assert_eq!(found.len(), 1);
        let hits = contents(paint, None, &root, &pattern("two").unwrap());
        assert!(hits.len() == 1 && hits[0].ends_with("Main.rs:2: Two words"));
        assert_eq!(tree_lines(paint, None, &root).len(), 3);
        std::fs::remove_dir_all(root).unwrap();
    }
}

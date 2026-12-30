//! Список файлов настроек для пункта «Изменить конфиг».

use std::fs;
use std::path::{Path, PathBuf};

use dimaster_config::Editing;

fn wanted(path: &Path, editing: &Editing) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    editing
        .extensions
        .iter()
        .any(|e| e.trim_start_matches('.') == ext)
}

fn skipped(path: &Path, editing: &Editing) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    editing.skip.iter().any(|s| s == name)
}

fn walk(dir: &Path, depth: usize, editing: &Editing, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() && depth > 0 && !skipped(&path, editing) {
            walk(&path, depth - 1, editing, out);
        } else if path.is_file() && wanted(&path, editing) {
            out.push(path);
        }
    }
}

// `local.lua` и `init.lua` первыми: правят чаще всего
fn rank(path: &Path, root: &Path) -> (u8, PathBuf) {
    let relative = path.strip_prefix(root).unwrap_or(path).to_path_buf();
    let first = matches!(relative.to_str(), Some("local.lua" | "init.lua"));
    (u8::from(!first), relative)
}

// первая строка-комментарий файла: чем он занят
pub(crate) fn headline(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    let line = text.lines().find_map(|l| l.trim_start().strip_prefix("--"));
    let line = line
        .map(|l| l.trim().trim_start_matches('-').trim())
        .unwrap_or_default();
    // до конца первого предложения: остальное в самом файле
    let first = line.split_once(". ").map_or(line, |(head, _)| head);
    first.trim_end_matches('.').to_owned()
}

fn expand(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(path),
    }
}

/// Каталог конфигов `dimash` (`$XDG_CONFIG_HOME/dimash` или `~/.config/dimash`).
pub(crate) fn dimash_config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        let p = PathBuf::from(dir);
        if !p.as_os_str().is_empty() {
            return Some(p.join("dimash"));
        }
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".config").join("dimash"))
}

/// Все подходящие файлы каталога настроек, `dimash` и `extra_dirs`; пути полные.
pub(crate) fn list(root: &Path, editing: &Editing) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(root, editing.depth, editing, &mut found);
    if let Some(dimash_dir) = dimash_config_dir().filter(|d| d != root && d.is_dir()) {
        walk(&dimash_dir, editing.depth, editing, &mut found);
    }
    for extra in &editing.extra_dirs {
        walk(&expand(extra), editing.depth, editing, &mut found);
    }
    found.sort_by_key(|p| rank(p, root));
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_lua_files_without_backups() {
        let root = std::env::temp_dir().join(format!("dimaster-files-{}", std::process::id()));
        for name in [
            "local.lua",
            "ui.lua",
            "x.bak",
            "plugins/a.lua",
            "backups/1/ui.lua",
        ] {
            let path = root.join(name);
            fs::create_dir_all(path.parent().expect("папка")).expect("папка");
            fs::write(path, "").expect("файл");
        }
        let found = list(&root, &Editing::default());
        let names: Vec<_> = found
            .iter()
            .filter_map(|p| p.strip_prefix(&root).ok())
            .collect();
        fs::remove_dir_all(&root).expect("уборка");
        let names: Vec<_> = names
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["local.lua", "plugins/a.lua", "ui.lua"]);
    }

    #[test]
    fn describes_a_file_by_its_first_comment() {
        let path = std::env::temp_dir().join(format!("dimaster-head-{}.lua", std::process::id()));
        fs::write(
            &path,
            "-- Личные правки. Применяются последними.\nreturn {}\n",
        )
        .expect("файл");
        assert_eq!(headline(&path), "Личные правки");
        fs::remove_file(&path).expect("уборка");
    }
}

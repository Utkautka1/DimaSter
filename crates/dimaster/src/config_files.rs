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

/// Все подходящие файлы каталога настроек и `extra_dirs`; пути полные.
pub(crate) fn list(root: &Path, editing: &Editing) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(root, editing.depth, editing, &mut found);
    for extra in &editing.extra_dirs {
        walk(Path::new(extra), editing.depth, editing, &mut found);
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
}

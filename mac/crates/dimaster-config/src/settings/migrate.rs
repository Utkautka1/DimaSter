//! Перенос настроек и раскладка файлов прежних версий по каталогам.
//!
//! 1. Переводит старые `settings/window.lua` (`decorations = "none"`) на `auto`.
//! 2. Переносит случайные `*.bak*` из корня в `backups/legacy/`.
//! 3. Переносит корневые `ui.lua`, `binds.lua`, `statusbar.lua`, `draw.lua`,
//!    `starship.toml`, `fetch.lua`, `view.lua`, `docker.lua`, `top.lua`, `tools.lua`
//!    в `settings/`, `ui/`, `tools/` и обновляет `lib/layers.lua` под `settings.ui`.

use std::path::Path;
use std::{fs, io};

// до режима `auto` мастер всегда писал `none`: это не выбор пользователя
const OLD_HEADERS: [(&str, &str); 2] = [
    (
        "-- Окно. decorations: own (своя рамка), system, none.",
        "-- Окно. decorations: auto, own (своя рамка), system, none.",
    ),
    (
        "-- Window. decorations: own (own frame), system, none.",
        "-- Window. decorations: auto, own (own frame), system, none.",
    ),
];
const OLD_VALUE: &str = "decorations = \"none\",";

const MOVES: [(&str, &str); 10] = [
    ("ui.lua", "settings/ui.lua"),
    ("binds.lua", "settings/binds.lua"),
    ("statusbar.lua", "ui/statusbar.lua"),
    ("draw.lua", "ui/draw.lua"),
    ("starship.toml", "ui/starship.toml"),
    ("fetch.lua", "tools/fetch.lua"),
    ("view.lua", "tools/view.lua"),
    ("docker.lua", "tools/docker.lua"),
    ("top.lua", "tools/top.lua"),
    ("tools.lua", "tools/tools.lua"),
];

fn upgraded(source: &str) -> Option<String> {
    let (old, new) = OLD_HEADERS.iter().find(|h| source.starts_with(h.0))?;
    source.contains(OLD_VALUE).then(|| {
        let source = source.replacen(old, new, 1);
        source.replacen(OLD_VALUE, "decorations = \"auto\",", 1)
    })
}

fn upgrade_window(directory: &Path) -> io::Result<bool> {
    let path = directory.join("settings/window.lua");
    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    let Some(new) = upgraded(&source) else {
        return Ok(false);
    };
    let backup = directory.join("backups/before-auto-frame");
    fs::create_dir_all(&backup)?;
    fs::write(backup.join("window.lua"), source)?;
    fs::write(path, new)?;
    Ok(true)
}

fn is_legacy_backup(name: &str) -> bool {
    if name.ends_with(".bak") {
        return true;
    }
    name.rsplit_once(".bak")
        .is_some_and(|(_, tail)| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()))
}

fn move_to_legacy(directory: &Path, path: &Path, name: &str) -> io::Result<bool> {
    let legacy = directory.join("backups/legacy");
    fs::create_dir_all(&legacy)?;
    let mut target = legacy.join(name);
    let mut n = 1u32;
    while target.exists() {
        target = legacy.join(format!("{name}.{n}"));
        n += 1;
    }
    fs::rename(path, target)?;
    Ok(true)
}

fn sweep_dir(root: &Path, sub: Option<&str>) -> io::Result<bool> {
    let dir = sub.map_or_else(|| root.to_path_buf(), |s| root.join(s));
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(false);
    };
    let mut changed = false;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && is_legacy_backup(name)
        {
            changed |= move_to_legacy(root, &path, name)?;
        }
    }
    Ok(changed)
}

fn sweep_backups(directory: &Path) -> io::Result<bool> {
    let mut changed = sweep_dir(directory, None)?;
    for sub in ["settings", "ui", "tools", "plugins", "profiles"] {
        changed |= sweep_dir(directory, Some(sub))?;
    }
    Ok(changed)
}

fn move_layout_files(directory: &Path) -> io::Result<bool> {
    let mut changed = false;
    for (old, new) in MOVES {
        let from = directory.join(old);
        let to = directory.join(new);
        if from.is_file() && !to.exists() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(from, to)?;
            changed = true;
        }
    }
    Ok(changed)
}

fn upgrade_layers(directory: &Path) -> io::Result<bool> {
    let path = directory.join("lib/layers.lua");
    let Ok(source) = fs::read_to_string(&path) else {
        return Ok(false);
    };
    let needle = "list[#list + 1] = \"ui\"";
    if source.contains("settings.ui") || !source.contains(needle) {
        return Ok(false);
    }
    let backup = directory.join("backups/legacy");
    fs::create_dir_all(&backup)?;
    if !backup.join("layers.lua").exists() {
        fs::write(backup.join("layers.lua"), &source)?;
    }
    let replacement = "if package.searchpath(\"settings.ui\", package.path) then\n    \
        list[#list + 1] = \"settings.ui\"\n  else\n    list[#list + 1] = \"ui\"\n  end";
    fs::write(path, source.replacen(needle, replacement, 1))?;
    Ok(true)
}

/// Применяет одноразовые миграции и раскладывает корневые файлы по подпапкам.
pub fn migrate(directory: &Path) -> io::Result<bool> {
    let a = upgrade_window(directory)?;
    let b = sweep_backups(directory)?;
    let c = move_layout_files(directory)?;
    let d = upgrade_layers(directory)?;
    Ok(a || b || c || d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrades_old_files_once() {
        let root = std::env::temp_dir().join(format!("dimaster-migrate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("settings")).expect("каталог");
        let file = root.join("settings/window.lua");
        let old = format!(
            "{}\nreturn {{ window = {{\n {OLD_VALUE}\n}} }}\n",
            OLD_HEADERS[0].0
        );
        fs::write(&file, &old).expect("файл");
        assert!(migrate(&root).expect("перенос"));
        let new = fs::read_to_string(&file).expect("чтение");
        assert!(new.contains("\"auto\""));
        let chosen = new.replace("\"auto\",", "\"none\",");
        fs::write(&file, &chosen).expect("файл");
        assert!(!migrate(&root).expect("повтор"));
        fs::remove_dir_all(root).expect("уборка");
    }

    #[test]
    fn tidies_root_backups_layout_and_layers() {
        let root = std::env::temp_dir().join(format!("dimaster-tidy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("lib")).expect("lib");
        fs::write(root.join("local.lua.bak2"), "x").unwrap();
        fs::write(root.join("ui.lua"), "return {}").unwrap();
        fs::write(root.join("fetch.lua"), "return {}").unwrap();
        fs::write(root.join("statusbar.lua"), "return {}").unwrap();
        fs::write(root.join("lib/layers.lua"), "list[#list + 1] = \"ui\"").unwrap();
        assert!(migrate(&root).unwrap());
        assert!(root.join("backups/legacy/local.lua.bak2").is_file());
        assert!(root.join("settings/ui.lua").is_file());
        assert!(root.join("tools/fetch.lua").is_file());
        assert!(root.join("ui/statusbar.lua").is_file());
        assert!(
            fs::read_to_string(root.join("lib/layers.lua"))
                .unwrap()
                .contains("settings.ui")
        );
        assert!(!migrate(&root).unwrap());
        fs::remove_dir_all(root).unwrap();
    }
}

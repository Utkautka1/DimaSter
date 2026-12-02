//! Перенос настроек, записанных прежними версиями. Файл прежней версии
//! узнаётся по комментарию мастера: после переноса он другой, поэтому
//! значение, выбранное пользователем позже, не трогается.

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

fn upgraded(source: &str) -> Option<String> {
    let (old, new) = OLD_HEADERS.iter().find(|h| source.starts_with(h.0))?;
    source.contains(OLD_VALUE).then(|| {
        let source = source.replacen(old, new, 1);
        source.replacen(OLD_VALUE, "decorations = \"auto\",", 1)
    })
}

/// `true`, если `settings/window.lua` переведён на `auto`; прежний файл
/// остаётся в `backups/`.
pub fn migrate(directory: &Path) -> io::Result<bool> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrades_old_files_once() {
        let root = std::env::temp_dir().join(format!("dimaster-migrate-{}", std::process::id()));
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
}

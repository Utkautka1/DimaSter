//! Копии файлов настроек перед тем, как программа их меняет или отдаёт
//! редактору. Лежат в `backups/edits/` каталога настроек; старые удаляются.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

const FOLDER: &str = "backups/edits";

// путь файла одним именем: `plugins/a.lua` → `plugins_a.lua`
fn flat(root: &Path, file: &Path) -> String {
    let relative = file.strip_prefix(root).unwrap_or(file);
    let text = relative.to_string_lossy();
    text.chars()
        .map(|c| if c == '/' || c == '\\' { '_' } else { c })
        .collect()
}

fn stamp() -> u128 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |d| d.as_millis())
}

// копии одного файла от старых к новым
fn copies(folder: &Path, name: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let suffix = format!("-{name}");
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(&suffix))
        })
        .collect();
    found.sort();
    found
}

/// Копирует `file` в `backups/edits/<время>-<имя>` и оставляет `keep` последних
/// копий; `keep == 0` — не копировать. Нет файла — нечего хранить.
pub(crate) fn save(root: &Path, file: &Path, keep: usize) -> io::Result<Option<PathBuf>> {
    if keep == 0 || !file.is_file() {
        return Ok(None);
    }
    let folder = root.join(FOLDER);
    fs::create_dir_all(&folder)?;
    let name = flat(root, file);
    let target = folder.join(format!("{:020}-{name}", stamp()));
    fs::copy(file, &target)?;
    let all = copies(&folder, &name);
    for old in all.iter().take(all.len().saturating_sub(keep)) {
        let _ = fs::remove_file(old);
    }
    Ok(Some(target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_latest_copies() {
        let root = std::env::temp_dir().join(format!("dimaster-backup-{}", std::process::id()));
        fs::create_dir_all(root.join("plugins")).expect("папка");
        let file = root.join("plugins/a.lua");
        fs::write(&file, "return {}").expect("файл");
        for _ in 0..4 {
            save(&root, &file, 2).expect("копия");
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        let kept = copies(&root.join(FOLDER), "plugins_a.lua");
        assert_eq!(kept.len(), 2);
        assert_eq!(save(&root, &file, 0).expect("выкл"), None);
        assert_eq!(save(&root, &root.join("нет.lua"), 2).expect("нет"), None);
        fs::remove_dir_all(root).expect("уборка");
    }
}

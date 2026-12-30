//! Временные файлы для просмотрщика: хранятся несколько последних.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

fn default_dir() -> Option<PathBuf> {
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache"));
    Some(cache.or(home)?.join("dimaster/view"))
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("output-"))
        })
        .collect();
    found.sort();
    found
}

/// Пишет содержимое в `output-<время>.<ext>` и оставляет `keep` последних файлов.
pub(crate) fn save(temp_dir: &str, ext: &str, content: &str, keep: usize) -> io::Result<PathBuf> {
    let dir = match temp_dir.is_empty() {
        true => default_dir().ok_or_else(|| io::Error::other("нет домашней папки"))?,
        false => PathBuf::from(temp_dir),
    };
    fs::create_dir_all(&dir)?;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("output-{stamp:020}-{seq:04}.{ext}"));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    file.write_all(content.as_bytes())?;
    let all = files(&dir);
    for old in all.iter().take(all.len().saturating_sub(keep.max(1))) {
        let _ = fs::remove_file(old);
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_latest_files() {
        let dir = std::env::temp_dir().join(format!("dimaster-viewout-{}", std::process::id()));
        for _ in 0..4 {
            save(&dir.to_string_lossy(), "csv", "a,b\n1,2", 2).expect("файл");
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        assert_eq!(files(&dir).len(), 2);
        fs::remove_dir_all(dir).expect("уборка");
    }
}

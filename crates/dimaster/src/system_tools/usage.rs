//! Что занимает место в папке (замена `du`, `dust`, `ncdu`). Ссылки не
//! проходятся, другие диски не затрагиваются, жёсткие ссылки считаются раз.

use std::collections::HashSet;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use dimaster_config::Tools;
use dimaster_i18n::trf;

use super::{bar, human};

#[derive(Default)]
struct Walk {
    device: u64,
    seen: HashSet<u64>,
    unreadable: usize,
}

impl Walk {
    // занятое на диске; обход без рекурсии, глубина дерева не ограничена стеком
    fn size(&mut self, root: &Path) -> u64 {
        let mut total = 0;
        let mut pending = vec![root.to_path_buf()];
        while let Some(path) = pending.pop() {
            let Ok(meta) = path.symlink_metadata() else {
                self.unreadable += 1;
                continue;
            };
            if meta.dev() != self.device
                || (meta.nlink() > 1 && !meta.is_dir() && !self.seen.insert(meta.ino()))
            {
                continue;
            }
            total += meta.blocks() * 512;
            if meta.is_dir() {
                self.push_children(&path, &mut pending);
            }
        }
        total
    }

    fn push_children(&mut self, directory: &Path, pending: &mut Vec<PathBuf>) {
        match std::fs::read_dir(directory) {
            Ok(entries) => pending.extend(entries.flatten().map(|e| e.path())),
            Err(_) => self.unreadable += 1,
        }
    }
}

/// Размеры прямых вложенных, крупные первыми, и число недоступных мест.
fn measure(directory: &Path) -> io::Result<(Vec<(u64, String)>, usize)> {
    let mut walk = Walk {
        device: directory.metadata()?.dev(),
        ..Walk::default()
    };
    let mut found = Vec::new();
    for entry in std::fs::read_dir(directory)?.flatten() {
        let slash = if entry.file_type().is_ok_and(|t| t.is_dir()) {
            "/"
        } else {
            ""
        };
        let name = format!("{}{slash}", entry.file_name().to_string_lossy());
        found.push((walk.size(&entry.path()), name));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Ok((found, walk.unreadable))
}

fn summary(total: u64, count: usize, unreadable: usize) {
    let count = count.to_string();
    let items = trf("всего: {count} объектов", &[("count", &count)]);
    println!("{:>6}  {items}", human(total));
    if unreadable > 0 {
        let places = unreadable.to_string();
        eprintln!("{}", trf("не прочитано: {count}", &[("count", &places)]));
    }
}

pub(crate) fn run(tools: &Tools, args: &[String]) -> io::Result<()> {
    let directory = args.first().map_or(".", String::as_str);
    let (found, unreadable) = measure(Path::new(directory))?;
    let total: u64 = found.iter().map(|f| f.0).sum();
    for (size, name) in found.iter().take(tools.rows) {
        let part = *size as f64 / total.max(1) as f64;
        println!(
            "{:>6}  {}  {name}",
            human(*size),
            bar(part, tools.bar_width)
        );
    }
    summary(total, found.len(), unreadable);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_and_ignores_symlinks() {
        let root = std::env::temp_dir().join(format!("dimaster-usage-{}", std::process::id()));
        std::fs::create_dir_all(root.join("big")).unwrap();
        std::fs::write(root.join("big/a"), vec![1u8; 200_000]).unwrap();
        std::fs::write(root.join("small"), "1").unwrap();
        std::os::unix::fs::symlink("/usr", root.join("link")).unwrap();
        let (found, unreadable) = measure(&root).unwrap();
        assert_eq!((found[0].1.as_str(), unreadable), ("big/", 0));
        assert!(found.iter().all(|f| f.0 < 10_000_000));
        std::fs::remove_dir_all(root).unwrap();
    }
}

//! `dimaster trash`: корзина по стандарту freedesktop, общая с файловыми
//! менеджерами. Ничего не удаляется безвозвратно и не затирается.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use dimaster_i18n::{tr, trf};

// путь в `.trashinfo` кодируется как в URL
fn encode(path: &Path) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"/-_.~".contains(&b);
    let bytes = path.as_os_str().as_encoded_bytes().iter();
    bytes
        .map(|&b| {
            if plain(b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn decode(text: &str) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    let mut parts = text.split('%');
    let mut out = parts.next().unwrap_or_default().as_bytes().to_vec();
    for part in parts {
        match part.get(..2).and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                out.extend_from_slice(&part.as_bytes()[2..]);
            }
            None => out.extend(format!("%{part}").into_bytes()),
        }
    }
    OsString::from_vec(out).into()
}

pub(crate) struct Bin {
    files: PathBuf,
    info: PathBuf,
}

impl Bin {
    pub(crate) fn at(root: &Path) -> io::Result<Self> {
        let (files, info) = (root.join("files"), root.join("info"));
        std::fs::create_dir_all(&files)?;
        std::fs::create_dir_all(&info)?;
        Ok(Self { files, info })
    }

    fn record(&self, name: &str) -> PathBuf {
        self.info.join(format!("{name}.trashinfo"))
    }

    // свободное имя занимается созданием записи, чтобы не затереть чужую
    fn reserve(&self, wanted: &str, origin: &Path) -> io::Result<String> {
        let text = format!(
            "[Trash Info]\nPath={}\nDeletionDate={}\n",
            encode(origin),
            now()
        );
        for index in 1.. {
            let name = if index == 1 {
                wanted.to_owned()
            } else {
                format!("{wanted}.{index}")
            };
            if self.files.join(&name).symlink_metadata().is_ok() {
                continue;
            }
            let file = std::fs::File::create_new(self.record(&name));
            match file {
                Ok(mut file) => {
                    return io::Write::write_all(&mut file, text.as_bytes()).map(|()| name);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        unreachable!("свободное имя всегда найдётся")
    }

    pub(crate) fn put(&self, path: &Path) -> io::Result<String> {
        path.symlink_metadata()?;
        // сама ссылка уходит в корзину, а не то, на что она указывает
        let name = path
            .file_name()
            .ok_or_else(|| io::Error::other(tr("это нельзя удалить")))?;
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
        let origin = parent.unwrap_or(Path::new(".")).canonicalize()?.join(name);
        let stored = self.reserve(&name.to_string_lossy(), &origin)?;
        let moved = move_entry(&origin, &self.files.join(&stored));
        if moved.is_err() {
            let _ = std::fs::remove_file(self.record(&stored));
        }
        moved.map(|()| stored)
    }

    fn origin(&self, name: &str) -> Option<PathBuf> {
        let text = std::fs::read_to_string(self.record(name)).ok()?;
        text.lines()
            .find_map(|l| l.strip_prefix("Path="))
            .map(decode)
    }

    /// Имя в корзине и прежнее место.
    pub(crate) fn list(&self) -> io::Result<Vec<(String, PathBuf)>> {
        let entries = std::fs::read_dir(&self.files)?.flatten();
        let names = entries.filter_map(|e| e.file_name().into_string().ok());
        let mut found: Vec<_> = names
            .filter_map(|n| Some((n.clone(), self.origin(&n)?)))
            .collect();
        found.sort();
        Ok(found)
    }

    pub(crate) fn restore(&self, name: &str) -> io::Result<PathBuf> {
        let missing = || io::Error::other(trf("в корзине нет: {name}", &[("name", name)]));
        let plain = Path::new(name).file_name().is_some_and(|f| f == name);
        let origin = self.origin(name).filter(|_| plain).ok_or_else(missing)?;
        if origin.symlink_metadata().is_ok() {
            let place = origin.display().to_string();
            return Err(io::Error::other(trf(
                "уже существует: {path}",
                &[("path", &place)],
            )));
        }
        move_entry(&self.files.join(name), &origin)?;
        std::fs::remove_file(self.record(name))?;
        Ok(origin)
    }
}

fn move_entry(from: &Path, to: &Path) -> io::Result<()> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_entry(from, to)?;
            remove_entry(from)
        }
        Err(e) => Err(e),
    }
}

fn copy_entry(from: &Path, to: &Path) -> io::Result<()> {
    let meta = from.symlink_metadata()?;
    if meta.is_symlink() {
        let target = std::fs::read_link(from)?;
        return std::os::unix::fs::symlink(target, to);
    }
    if meta.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_entry(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    std::fs::copy(from, to).map(|_| ())
}

fn remove_entry(path: &Path) -> io::Result<()> {
    if path.symlink_metadata()?.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

// местное время без зависимостей: этим форматом пользуются файловые менеджеры
fn now() -> String {
    let output = std::process::Command::new("date")
        .arg("+%Y-%m-%dT%H:%M:%S")
        .output();
    output
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn home_bin(own: &str) -> io::Result<Bin> {
    if !own.is_empty() {
        return Bin::at(Path::new(own));
    }
    let data = crate::storage::history_store::data_dir();
    let share = data.as_deref().and_then(Path::parent);
    let share = share.ok_or_else(|| io::Error::other(tr("не найден домашний каталог")))?;
    Bin::at(&share.join("Trash"))
}

fn put_all(bin: &Bin, paths: &[String]) -> io::Result<()> {
    let lua = dimaster_config::ToolsLua::load_default();
    for path in paths {
        if let Some(tools) = &lua {
            tools.trash_allow(path).map_err(io::Error::other)?;
        }
        bin.put(Path::new(path))
            .map_err(|e| io::Error::other(format!("{path}: {e}")))?;
    }
    Ok(())
}

/// `trash файл…`, `trash --list`, `trash --restore имя`.
pub(crate) fn run(own: &str, args: &[String]) -> io::Result<()> {
    let bin = home_bin(own)?;
    match args {
        [flag] if flag == "--list" => {
            for (name, origin) in bin.list()? {
                println!("{name}\t{}", origin.display());
            }
            Ok(())
        }
        [flag, name] if flag == "--restore" => {
            println!("{}", bin.restore(name)?.display());
            Ok(())
        }
        [first, ..] if !first.starts_with('-') => put_all(&bin, args),
        [separator, rest @ ..] if separator == "--" => put_all(&bin, rest),
        _ => Err(io::Error::other(tr(
            "использование: trash файл… | --list | --restore имя",
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletes_and_restores_without_overwriting() {
        let root = std::env::temp_dir().join(format!("dimaster-trash-{}", std::process::id()));
        let bin = Bin::at(&root.join("Trash")).unwrap();
        let file = root.join("мой файл.txt");
        std::fs::write(&file, "1").unwrap();
        let first = bin.put(&file).unwrap();
        std::fs::write(&file, "2").unwrap();
        let second = bin.put(&file).unwrap();
        assert_ne!(first, second);
        assert_eq!(bin.list().unwrap().len(), 2);
        let back = bin.restore(&first).unwrap();
        assert_eq!(std::fs::read_to_string(&back).unwrap(), "1");
        assert!(bin.restore(&second).is_err());
        assert!(bin.restore("../x").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

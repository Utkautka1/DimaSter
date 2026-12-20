//! `dimaster unpack` и `dimaster pack`: формат узнаётся по имени, а нужную
//! программу задают настройки. Существующие файлы не перезаписываются.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use dimaster_config::Tools;
use dimaster_i18n::{tr, trf};

// самое длинное окончание: `.tar.gz` важнее `.gz`
fn matched<'a>(
    table: &'a [(String, Vec<String>)],
    file: &str,
) -> Option<&'a (String, Vec<String>)> {
    let lower = file.to_lowercase();
    let fits = table.iter().filter(|t| lower.ends_with(&t.0));
    fits.max_by_key(|t| t.0.len())
}

fn unknown(file: &str) -> io::Error {
    io::Error::other(trf("неизвестный формат архива: {name}", &[("name", file)]))
}

// имя, начинающееся с `-`, программа приняла бы за ключ
fn guarded(path: &str) -> String {
    match path.starts_with('-') {
        true => format!("./{path}"),
        false => path.to_owned(),
    }
}

fn command(template: &[String], file: &str, dir: &str, files: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for word in template {
        match word.as_str() {
            "{files}" => out.extend(files.iter().map(|f| guarded(f))),
            _ => out.push(word.replace("{file}", &guarded(file)).replace("{dir}", dir)),
        }
    }
    out
}

fn execute(words: &[String]) -> io::Result<()> {
    let (program, args) = words
        .split_first()
        .ok_or_else(|| io::Error::other(tr("пустая команда")))?;
    let status = Command::new(program).args(args).status();
    let status = status.map_err(|e| io::Error::other(format!("{program}: {e}")))?;
    match status.success() {
        true => Ok(()),
        false => Err(io::Error::other(format!("{program}: {status}"))),
    }
}

// своя новая папка: архив без общего каталога не засорит текущий
fn fresh_directory(base: &str) -> io::Result<PathBuf> {
    for index in 1.. {
        let name = if index == 1 {
            base.to_owned()
        } else {
            format!("{base}.{index}")
        };
        match std::fs::create_dir(&name) {
            Ok(()) => return Ok(guarded(&name).into()),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    unreachable!("свободное имя всегда найдётся")
}

fn unpack_one(tools: &Tools, file: &str) -> io::Result<PathBuf> {
    let (ending, template) = matched(&tools.unpackers, file).ok_or_else(|| unknown(file))?;
    std::fs::metadata(file).map_err(|e| io::Error::other(format!("{file}: {e}")))?;
    let name = Path::new(file)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| unknown(file))?;
    let stem = &name[..name.len().saturating_sub(ending.len())];
    let directory = fresh_directory(if stem.is_empty() { "unpacked" } else { stem })?;
    let done = execute(&command(template, file, &directory.to_string_lossy(), &[]));
    if done.is_err() {
        // пустая папка после неудачи не нужна; с файлами она останется
        let _ = std::fs::remove_dir(&directory);
    }
    done.map(|()| directory)
}

pub(crate) fn unpack(tools: &Tools, files: &[String]) -> io::Result<()> {
    for file in files {
        println!("{}", unpack_one(tools, file)?.display());
    }
    Ok(())
}

pub(crate) fn pack(tools: &Tools, args: &[String]) -> io::Result<()> {
    let [target, files @ ..] = args else {
        return Err(io::Error::other(tr("использование: pack архив файл…")));
    };
    if files.is_empty() {
        return Err(io::Error::other(tr("использование: pack архив файл…")));
    }
    let (_, template) = matched(&tools.packers, target).ok_or_else(|| unknown(target))?;
    if Path::new(target).exists() {
        return Err(io::Error::other(trf(
            "уже существует: {path}",
            &[("path", target)],
        )));
    }
    execute(&command(template, target, "", files))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_longest_ending_and_guards_dashes() {
        let tools = Tools::default();
        let (ending, template) = matched(&tools.unpackers, "A.TAR.GZ").unwrap();
        assert_eq!(ending, ".tar.gz");
        let words = command(template, "-x.tar.gz", "out", &[]);
        assert_eq!(words, ["tar", "-xf", "./-x.tar.gz", "-C", "out"]);
        assert!(matched(&tools.packers, "a.rar").is_none());
    }
}

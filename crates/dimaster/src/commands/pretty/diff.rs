//! `dimaster changes`: unified diff с номерами строк и выделением той части
//! строки, что изменилась. Источник — `git diff`, два файла или труба.

use std::io::{self, IsTerminal, Read, Write};
use std::process::Command;

use dimaster_config::Files;
use dimaster_i18n::tr;

use super::{Paint, clean};

/// Границы различия в символах: общие начало и конец отбрасываются.
fn changed(old: &[char], new: &[char]) -> (usize, usize) {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let longest = old.len().min(new.len()) - start;
    let tail = old.iter().rev().zip(new.iter().rev());
    let end = tail.take(longest).take_while(|(a, b)| a == b).count();
    (start, end)
}

struct Printer<'a> {
    paint: Paint<'a>,
    // номера следующих строк старого и нового файла
    old: usize,
    new: usize,
    removed: Vec<String>,
    added: Vec<String>,
    inside: bool,
    out: Vec<String>,
}

impl Printer<'_> {
    fn gutter(&self, old: Option<usize>, new: Option<usize>) -> String {
        let number = |n: Option<usize>| n.map_or(String::new(), |n| n.to_string());
        let mark = self.paint.symbol("gutter");
        let text = format!("{:>4} {:>4} {mark}", number(old), number(new));
        self.paint.apply("gutter", &text)
    }

    // строка пары: различие красится стилем `…_word`
    fn body(&self, style: &str, text: &str, pair: Option<&str>) -> String {
        let chars: Vec<char> = text.chars().collect();
        let other: Vec<char> = pair.unwrap_or_default().chars().collect();
        let (start, end) = changed(&chars, &other);
        // совсем разные строки целиком выделять незачем
        if pair.is_none() || start + end == 0 {
            return self.paint.apply(style, text);
        }
        let part = |range: std::ops::Range<usize>| chars[range].iter().collect::<String>();
        let middle = start..chars.len() - end;
        let strong = format!("{style}_word");
        [
            self.paint.apply(style, &part(0..start)),
            self.paint.apply(&strong, &part(middle.clone())),
            self.paint.apply(style, &part(middle.end..chars.len())),
        ]
        .concat()
    }

    // накопленные удаления и добавления сравниваются попарно
    fn flush(&mut self) {
        let (removed, added) = (
            std::mem::take(&mut self.removed),
            std::mem::take(&mut self.added),
        );
        for (index, text) in removed.iter().enumerate() {
            let body = self.body("removed", text, added.get(index).map(String::as_str));
            self.out
                .push(format!("{} - {body}", self.gutter(Some(self.old), None)));
            self.old += 1;
        }
        for (index, text) in added.iter().enumerate() {
            let body = self.body("added", text, removed.get(index).map(String::as_str));
            self.out
                .push(format!("{} + {body}", self.gutter(None, Some(self.new))));
            self.new += 1;
        }
    }

    fn context(&mut self, text: &str) {
        let line = format!("{}   {text}", self.gutter(Some(self.old), Some(self.new)));
        self.out.push(line);
        (self.old, self.new) = (self.old + 1, self.new + 1);
    }

    // `@@ -12,3 +14,4 @@ заголовок`
    fn hunk(&mut self, line: &str) {
        let start = |mark: char| {
            let found = line.split_whitespace().find_map(|w| w.strip_prefix(mark))?;
            found.split(',').next()?.parse::<usize>().ok()
        };
        (self.old, self.new) = (start('-').unwrap_or(1), start('+').unwrap_or(1));
        self.inside = true;
        self.out.push(self.paint.apply("hunk", line));
    }

    fn header(&mut self, line: &str) {
        if let Some(name) = line.strip_prefix("+++ ") {
            let name = name.strip_prefix("b/").unwrap_or(name);
            self.out.push(self.paint.apply("heading", name));
        } else if line.starts_with("Binary ") || line.starts_with("rename ") {
            self.out.push(self.paint.apply("comment", line));
        }
    }

    fn line(&mut self, line: &str) {
        if line.starts_with("diff ") {
            self.flush();
            self.inside = false;
        } else if line.starts_with("@@ ") {
            self.flush();
            self.hunk(line);
        } else if !self.inside {
            self.header(line);
        } else if let Some(text) = line.strip_prefix('-') {
            self.removed.push(text.to_owned());
        } else if let Some(text) = line.strip_prefix('+') {
            self.added.push(text.to_owned());
        } else if let Some(text) = line.strip_prefix(' ') {
            self.flush();
            self.context(text);
        }
    }
}

fn render(paint: Paint<'_>, diff: &str) -> Vec<String> {
    let mut printer = Printer {
        paint,
        old: 1,
        new: 1,
        removed: Vec::new(),
        added: Vec::new(),
        inside: false,
        out: Vec::new(),
    };
    diff.lines().for_each(|line| printer.line(&clean(line)));
    printer.flush();
    printer.out
}

// молчание на экране выглядит как поломка
fn screen(paint: Paint<'_>, data: &[u8]) -> Vec<String> {
    let lines = render(paint, &String::from_utf8_lossy(data));
    match lines.is_empty() {
        true => vec![paint.apply("comment", &tr("изменений нет"))],
        false => lines,
    }
}

// два существующих файла сравниваются и вне репозитория
fn git(words: &[String], args: &[String]) -> io::Result<Vec<u8>> {
    let files = args.len() == 2 && args.iter().all(|a| std::path::Path::new(a).is_file());
    let (program, rest) = words
        .split_first()
        .ok_or_else(|| io::Error::other(tr("пустая команда")))?;
    let mut command = Command::new(program);
    command.args(rest);
    if files {
        command.args(["--no-index", "--"]);
    }
    let output = command
        .args(args)
        .stderr(std::process::Stdio::inherit())
        .output()?;
    // `--no-index` отвечает 1, когда файлы различаются
    match output.status.code() {
        Some(0) => Ok(output.stdout),
        Some(1) if files => Ok(output.stdout),
        _ => Err(io::Error::other(tr("git diff завершился с ошибкой"))),
    }
}

fn source(files: &Files, args: &[String]) -> io::Result<Vec<u8>> {
    if !args.is_empty() || io::stdin().is_terminal() {
        return git(&files.diff_command, args);
    }
    let mut data = Vec::new();
    io::stdin().read_to_end(&mut data)?;
    Ok(data)
}

/// `changes [аргументы git diff]`, `changes a b` или `… | changes`.
pub(crate) fn run(files: &Files, args: &[String]) -> io::Result<()> {
    let data = source(files, args)?;
    let colored = io::stdout().is_terminal();
    let mut out = io::stdout().lock();
    let written = match colored {
        false => out.write_all(&data),
        true => screen(Paint { files, colored }, &data)
            .iter()
            .try_for_each(|line| writeln!(out, "{line}")),
    };
    match written {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_lines_and_marks_the_difference() {
        let files = Files::default();
        let plain = Paint {
            files: &files,
            colored: false,
        };
        let diff = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -7,2 +7,2 @@\n same\n---x\n+++y";
        let shown = render(plain, diff);
        assert_eq!(shown[0], "f");
        assert_eq!(shown[2], "   7    7 │   same");
        assert_eq!(shown[3], "   8      │ - --x");
        assert_eq!(shown[4], "        8 │ + ++y");
        let letters = |s: &str| s.chars().collect::<Vec<_>>();
        assert_eq!(
            changed(&letters("let a = 1;"), &letters("let a = 22;")),
            (8, 1)
        );
        assert_eq!(changed(&letters("aa"), &letters("aaa")), (2, 0));
    }
}

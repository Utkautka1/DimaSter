//! Разбор флагов запуска, совместимых с `foot`, `kitty` и `ghostty`.
//!
//! Флаги снимаются до подкоманды, `-e` или `--`, в любом порядке, и
//! поддерживают как `--flag value`, так и `--flag=value`.

use std::path::PathBuf;

use dimaster_config::Config;

/// Параметры окна, заданные через командную строку на один запуск.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct LaunchFlags {
    pub(crate) class: Option<String>,
    pub(crate) title: Option<String>,
    pub(crate) directory: Option<PathBuf>,
    pub(crate) fullscreen: bool,
    pub(crate) hold: bool,
    pub(crate) font: Option<String>,
    pub(crate) font_size: Option<f32>,
    pub(crate) version: bool,
}

impl LaunchFlags {
    /// Применяет переопределения шрифта к загруженному конфигу.
    pub(crate) fn apply_to(&self, config: &mut Config) {
        if let Some(font) = &self.font {
            config.font_family = Some(font.clone());
        }
        if let Some(size) = self.font_size {
            config.font_size = size;
        }
    }
}

/// Разбирает флаги до `-e`, `--` или первой позиционной подкоманды.
///
/// Возвращает `(флаги, оставшиеся аргументы)`.
pub(crate) fn parse(args: Vec<String>) -> (LaunchFlags, Vec<String>) {
    let mut flags = LaunchFlags::default();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == "-e" || arg == "--" || !arg.starts_with('-') {
            break;
        }
        let step = consume(&mut flags, &args[index..]);
        if step == 0 {
            break;
        }
        index += step;
    }
    (flags, args[index..].to_vec())
}

fn value_of<'a>(rest: &'a [String], long: &str, short: &[&str]) -> Option<(&'a str, usize)> {
    let first = rest.first()?;
    if let Some(val) = first.strip_prefix(long).and_then(|s| s.strip_prefix('=')) {
        return Some((val, 1));
    }
    if first == long || short.contains(&first.as_str()) {
        return rest.get(1).map(|v| (v.as_str(), 2));
    }
    None
}

fn consume(flags: &mut LaunchFlags, rest: &[String]) -> usize {
    if let Some(step) = consume_bool(flags, &rest[0]) {
        return step;
    }
    consume_value(flags, rest)
}

fn consume_bool(flags: &mut LaunchFlags, arg: &str) -> Option<usize> {
    match arg {
        "--fullscreen" | "-F" => flags.fullscreen = true,
        "--hold" => flags.hold = true,
        "--version" | "-V" | "-v" => flags.version = true,
        _ => return None,
    }
    Some(1)
}

fn consume_value(flags: &mut LaunchFlags, rest: &[String]) -> usize {
    if let Some((v, n)) = value_of(rest, "--class", &[]).or_else(|| value_of(rest, "--app-id", &[]))
    {
        flags.class = Some(v.to_owned());
        return n;
    }
    if let Some((v, n)) =
        value_of(rest, "--title", &["-T"]).or_else(|| value_of(rest, "--window-title", &[]))
    {
        flags.title = Some(v.to_owned());
        return n;
    }
    if let Some((v, n)) = value_of(rest, "--working-directory", &["-D"])
        .or_else(|| value_of(rest, "--directory", &["-d"]))
    {
        flags.directory = Some(PathBuf::from(v));
        return n;
    }
    consume_font(flags, rest)
}

fn consume_font(flags: &mut LaunchFlags, rest: &[String]) -> usize {
    if let Some((v, n)) = value_of(rest, "--font", &[]) {
        flags.font = Some(v.to_owned());
        return n;
    }
    if let Some((v, n)) = value_of(rest, "--font-size", &[]) {
        if let Ok(parsed) = v.parse::<f32>()
            && parsed.is_finite()
            && parsed > 0.0
        {
            flags.font_size = Some(parsed);
        }
        return n;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parses_combined_foot_kitty_ghostty_flags() {
        let input = vec_s(&[
            "--app-id",
            "float",
            "-T",
            "btop",
            "--working-directory=/tmp",
            "--font-size=15.5",
            "-F",
            "--hold",
            "-e",
            "btop",
        ]);
        let (flags, rest) = parse(input);
        assert_eq!(flags.class.as_deref(), Some("float"));
        assert_eq!(flags.title.as_deref(), Some("btop"));
        assert_eq!(flags.directory, Some(PathBuf::from("/tmp")));
        assert_eq!(flags.font_size, Some(15.5));
        assert!(flags.fullscreen && flags.hold);
        assert_eq!(rest, vec_s(&["-e", "btop"]));
    }

    #[test]
    fn double_dash_and_subcommands_stop_flag_parsing() {
        let (flags, rest) = parse(vec_s(&["--title=logs", "--", "tail", "-f", "a"]));
        assert_eq!(flags.title.as_deref(), Some("logs"));
        assert_eq!(rest, vec_s(&["--", "tail", "-f", "a"]));

        let (flags, rest) = parse(vec_s(&["--version"]));
        assert!(flags.version);
        assert!(rest.is_empty());

        let (flags, rest) = parse(vec_s(&["view", "a.csv"]));
        assert_eq!(flags, LaunchFlags::default());
        assert_eq!(rest, vec_s(&["view", "a.csv"]));
    }
}

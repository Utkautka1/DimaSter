//! Файлы `.m`: это MATLAB (Octave) или Objective-C, различаются по содержимому.

use std::path::Path;

use super::source::{Source, plain};

// сколько скриптов получают свои команды
const SCRIPTS: usize = 6;
// по началу файла видно, что это не MATLAB
const OBJC_MARKS: [&str; 3] = ["#import", "@interface", "@implementation"];

fn m_files(directory: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let names = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned());
    let mut found: Vec<String> = names.filter(|n| n.ends_with(".m") && plain(n)).collect();
    found.sort();
    found
}

fn objective_c(source: &Source, file: &str) -> bool {
    let head: String = source
        .read(file)
        .unwrap_or_default()
        .chars()
        .take(4096)
        .collect();
    OBJC_MARKS.iter().any(|m| head.contains(m))
}

pub(super) fn commands(source: &Source) -> Vec<String> {
    let files = m_files(source.directory);
    if files.iter().any(|f| objective_c(source, f)) {
        return vec!["clang -fobjc-arc -framework Foundation -o main *.m".to_owned()];
    }
    let scripts = files.iter().take(SCRIPTS);
    let run = |f: &String| {
        [
            format!("matlab -batch \"run('{f}')\""),
            format!("octave-cli {f}"),
        ]
    };
    scripts.flat_map(run).collect()
}

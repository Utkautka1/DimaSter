//! Команды проекта в текущей папке: `justfile`, `Makefile`, `package.json`
//! и свои по файлам-признакам. Файлы только читаются, ничего не запускается.

use std::path::Path;

use dimaster_config::Project;

// чужой репозиторий может принести огромный файл
fn read(directory: &Path, name: &str, max_kb: u64) -> Option<String> {
    let path = directory.join(name);
    let small = std::fs::metadata(&path)
        .is_ok_and(|m| m.is_file() && m.len() <= max_kb.saturating_mul(1024));
    small.then(|| std::fs::read_to_string(path).ok()).flatten()
}

// имя уходит в строку shell, поэтому только безопасные знаки
fn plain(name: &str) -> bool {
    let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.' | '/');
    !name.is_empty() && !name.starts_with(['-', '.', '_']) && name.chars().all(safe)
}

/// Имя цели или рецепта в начале строки `имя [аргументы]:`.
fn target(line: &str) -> Option<&str> {
    if line.starts_with(char::is_whitespace) || line.starts_with('#') {
        return None;
    }
    let (head, rest) = line.split_once(':')?;
    // `x := 1` и `x ::= 1` — присваивания
    if rest.starts_with('=') || rest.starts_with(":=") || head.contains('=') {
        return None;
    }
    let name = head.split_whitespace().next()?.trim_start_matches('@');
    plain(name).then_some(name)
}

fn targets(directory: &Path, files: &[String], runner: &str, max_kb: u64) -> Vec<String> {
    let text = files
        .iter()
        .find_map(|f| read(directory, f, max_kb))
        .unwrap_or_default();
    let names = text.lines().filter_map(target);
    names.map(|name| format!("{runner} {name}")).collect()
}

fn scripts(directory: &Path, runner: &str, max_kb: u64) -> Vec<String> {
    let json = read(directory, "package.json", max_kb)
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    let Some(found) = json.as_ref().and_then(|j| j.get("scripts")?.as_object()) else {
        return Vec::new();
    };
    let names = found.keys().filter(|n| plain(n));
    names.map(|name| format!("{runner} {name}")).collect()
}

pub(crate) fn commands(directory: &Path, project: &Project) -> Vec<String> {
    let mut found = Vec::new();
    let max = project.max_kb;
    if project.just {
        let files = &project.just_files;
        found.extend(targets(directory, files, &project.just_run, max));
    }
    if project.make {
        let files = &project.make_files;
        found.extend(targets(directory, files, &project.make_run, max));
    }
    if !project.npm.is_empty() {
        found.extend(scripts(directory, &project.npm, max));
    }
    let marked = project
        .files
        .iter()
        .filter(|f| directory.join(&f.0).exists());
    found.extend(marked.flat_map(|f| f.1.iter().cloned()));
    let mut seen = std::collections::HashSet::new();
    found.retain(|c| seen.insert(c.clone()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_targets_and_skips_assignments() {
        assert_eq!(target("build: deps"), Some("build"));
        assert_eq!(target("@test arg:"), Some("test"));
        for line in ["x := 1", "\techo a:b", ".PHONY: a", "# c: d", "$(OBJ): x"] {
            assert_eq!(target(line), None, "{line}");
        }
    }

    #[test]
    fn collects_from_the_directory() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let found = commands(here, &Project::default());
        assert_eq!(found, ["cargo build", "cargo test", "cargo run"]);
    }
}

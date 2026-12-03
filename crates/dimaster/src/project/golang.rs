//! Go: `go.mod` и пакеты `main` в корне и в `cmd/*`.

use super::source::{Source, keys};

// `package main` в корне — значит, `go run .` запускает программу
fn root_is_main(source: &Source) -> bool {
    let Ok(entries) = std::fs::read_dir(source.directory) else {
        return false;
    };
    let files = entries.flatten().map(|e| e.path());
    let go = files.filter(|p| p.extension().is_some_and(|e| e == "go"));
    go.filter_map(|p| std::fs::read_to_string(p).ok())
        .any(|text| text.lines().any(|l| l.trim() == "package main"))
}

fn commands_in_cmd(source: &Source) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(source.directory.join("cmd")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    keys(names.iter().map(String::as_str))
}

pub(super) fn commands(source: &Source) -> Vec<String> {
    if !source.exists("go.mod") {
        return Vec::new();
    }
    let mut found = vec!["go build ./...".to_owned(), "go test ./...".to_owned()];
    if root_is_main(source) {
        found.push("go run .".to_owned());
    }
    found.extend(
        commands_in_cmd(source)
            .iter()
            .map(|n| format!("go run ./cmd/{n}")),
    );
    found.extend(["go vet ./...", "go fmt ./...", "go mod tidy"].map(str::to_owned));
    found
}

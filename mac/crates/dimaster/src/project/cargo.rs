//! Cargo: пакет, рабочее пространство, бинарники, примеры и `[alias]`.

use std::path::Path;

use toml::Value;

use super::source::{Source, keys};

fn names_in(directory: &Path, folder: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(directory.join(folder)) else {
        return Vec::new();
    };
    let files = entries.flatten().map(|e| e.path());
    let mut found: Vec<String> = files
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_owned()))
        .collect();
    found.sort();
    found
}

fn table_names(manifest: &Value, key: &str) -> Vec<String> {
    let found = manifest.get(key).and_then(Value::as_array);
    let named = found.into_iter().flatten();
    named
        .filter_map(|t| t.get("name")?.as_str().map(str::to_owned))
        .collect()
}

// `crates/*` раскрывается по папкам с Cargo.toml, остальное — путь как есть
fn members(directory: &Path, manifest: &Value) -> Vec<String> {
    let list = manifest
        .get("workspace")
        .and_then(|w| w.get("members")?.as_array());
    let mut found = Vec::new();
    for member in list.into_iter().flatten().filter_map(Value::as_str) {
        match member.strip_suffix("/*") {
            Some(parent) => found.extend(names_in_dirs(directory, parent)),
            None => found.push(member.to_owned()),
        }
    }
    found
}

fn names_in_dirs(directory: &Path, parent: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(directory.join(parent)) else {
        return Vec::new();
    };
    let mut dirs: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().join("Cargo.toml").is_file())
        .map(|e| format!("{parent}/{}", e.file_name().to_string_lossy()))
        .collect();
    dirs.sort();
    dirs
}

// пакеты рабочего пространства, у которых есть что запускать
fn runnable(source: &Source, manifest: &Value) -> Vec<String> {
    let mut found = Vec::new();
    for member in members(source.directory, manifest) {
        let path = source.directory.join(&member);
        let text = std::fs::read_to_string(path.join("Cargo.toml")).ok();
        let package: Option<Value> = text.and_then(|t| toml::from_str(&t).ok());
        let name = package
            .as_ref()
            .and_then(|p| p.get("package")?.get("name")?.as_str());
        let has_main = path.join("src/main.rs").is_file() || path.join("src/bin").is_dir();
        found.extend(name.filter(|_| has_main).map(str::to_owned));
    }
    found
}

fn aliases(source: &Source) -> Vec<String> {
    let config = source
        .toml(".cargo/config.toml")
        .or_else(|| source.toml(".cargo/config"));
    let table = config.as_ref().and_then(|c| c.get("alias")?.as_table());
    let found = table.map(|t| keys(t.keys().map(String::as_str)));
    found
        .unwrap_or_default()
        .iter()
        .map(|n| format!("cargo {n}"))
        .collect()
}

fn binaries(source: &Source, manifest: &Value) -> Vec<String> {
    let mut bins = table_names(manifest, "bin");
    bins.extend(names_in(source.directory, "src/bin"));
    bins.sort();
    bins.dedup();
    let has_main = source.exists("src/main.rs");
    let mut out = Vec::new();
    if has_main || !bins.is_empty() {
        out.push("cargo run".to_owned());
    }
    let many = bins.len() + usize::from(has_main) > 1;
    let named = bins.iter().filter(|_| many);
    out.extend(
        keys(named.map(String::as_str))
            .iter()
            .map(|b| format!("cargo run --bin {b}")),
    );
    out
}

fn examples(source: &Source, manifest: &Value) -> Vec<String> {
    let mut all = table_names(manifest, "example");
    all.extend(names_in(source.directory, "examples"));
    all.sort();
    all.dedup();
    keys(all.iter().map(String::as_str))
        .iter()
        .map(|e| format!("cargo run --example {e}"))
        .collect()
}

pub(super) fn commands(source: &Source) -> Vec<String> {
    let Some(manifest) = source.toml("Cargo.toml") else {
        return Vec::new();
    };
    let mut found = vec!["cargo build".to_owned(), "cargo test".to_owned()];
    found.extend(binaries(source, &manifest));
    found.extend(examples(source, &manifest));
    if manifest.get("workspace").is_some() {
        found.extend(["cargo build --workspace", "cargo test --workspace"].map(str::to_owned));
        let packages = runnable(source, &manifest);
        found.extend(
            keys(packages.iter().map(String::as_str))
                .iter()
                .map(|p| format!("cargo run -p {p}")),
        );
    }
    found.extend(["cargo clippy", "cargo fmt"].map(str::to_owned));
    found.extend(aliases(source));
    found
}

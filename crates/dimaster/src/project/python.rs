//! Python: задачи из `pyproject.toml` у poe, pdm, poetry и hatch.

use toml::Value;

use super::source::{Source, keys};

// ключи таблицы по пути `tool.poe.tasks`
fn table_keys(manifest: &Value, path: &[&str]) -> Vec<String> {
    let found = path.iter().try_fold(manifest, |v, key| v.get(*key));
    let table = found.and_then(Value::as_table);
    table
        .map(|t| keys(t.keys().map(String::as_str)))
        .unwrap_or_default()
}

fn with(prefix: &str, names: Vec<String>) -> Vec<String> {
    names.iter().map(|n| format!("{prefix} {n}")).collect()
}

// сценарии окружений hatch: `hatch run имя` у default, `hatch run окружение:имя` у остальных
fn hatch(manifest: &Value) -> Vec<String> {
    let envs = manifest
        .get("tool")
        .and_then(|t| t.get("hatch")?.get("envs")?.as_table());
    let mut found = Vec::new();
    for (env, body) in envs.into_iter().flatten() {
        let scripts = body.get("scripts").and_then(Value::as_table);
        let names = scripts
            .map(|s| keys(s.keys().map(String::as_str)))
            .unwrap_or_default();
        let prefix = if env == "default" {
            String::new()
        } else {
            format!("{env}:")
        };
        found.extend(names.iter().map(|n| format!("hatch run {prefix}{n}")));
    }
    found
}

pub(super) fn commands(source: &Source) -> Vec<String> {
    let Some(manifest) = source.toml("pyproject.toml") else {
        return Vec::new();
    };
    let mut found = with("poe", table_keys(&manifest, &["tool", "poe", "tasks"]));
    found.extend(with(
        "pdm run",
        table_keys(&manifest, &["tool", "pdm", "scripts"]),
    ));
    found.extend(with(
        "poetry run",
        table_keys(&manifest, &["tool", "poetry", "scripts"]),
    ));
    found.extend(hatch(&manifest));
    found
}

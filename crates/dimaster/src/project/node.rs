//! Сценарии из JSON: `package.json` (npm, yarn, pnpm, bun), `composer.json`
//! и `deno.json`/`deno.jsonc`.

use serde_json::Value;

use super::source::{Source, keys};

// менеджер: поле `packageManager`, затем lock-файл, затем npm
fn manager(source: &Source, package: &Value) -> String {
    let own = &source.project.npm;
    if own != "auto" {
        return own.clone();
    }
    let field = package.get("packageManager").and_then(Value::as_str);
    let name = field.and_then(|f| f.split('@').next()).unwrap_or_default();
    let by_lock = [
        ("pnpm-lock.yaml", "pnpm"),
        ("yarn.lock", "yarn"),
        ("bun.lockb", "bun"),
        ("bun.lock", "bun"),
    ];
    let locked = by_lock.iter().find(|l| source.exists(l.0)).map(|l| l.1);
    let chosen = Some(name).filter(|n| !n.is_empty()).or(locked);
    match chosen.unwrap_or("npm") {
        "yarn" => "yarn".to_owned(),
        other => format!("{other} run"),
    }
}

// `pretest` и `postbuild` запускает сам менеджер вокруг `test` и `build`
fn is_hook(name: &str, all: &[String]) -> bool {
    let base = name
        .strip_prefix("pre")
        .or_else(|| name.strip_prefix("post"));
    base.is_some_and(|b| all.iter().any(|n| n == b))
}

fn object_keys(json: &Value, section: &str) -> Vec<String> {
    let found = json.get(section).and_then(Value::as_object);
    found
        .map(|o| keys(o.keys().map(String::as_str)))
        .unwrap_or_default()
}

fn scripts(source: &Source) -> Vec<String> {
    let Some(package) = source.json("package.json") else {
        return Vec::new();
    };
    let runner = manager(source, &package);
    if runner.is_empty() {
        return Vec::new();
    }
    let all = object_keys(&package, "scripts");
    let shown = all.iter().filter(|n| !is_hook(n, &all));
    shown.map(|name| format!("{runner} {name}")).collect()
}

fn composer(source: &Source) -> Vec<String> {
    let json = source.json("composer.json");
    let names = json.map(|j| object_keys(&j, "scripts")).unwrap_or_default();
    // события самого composer (`post-install-cmd`) запускать вручную незачем
    let own = names
        .iter()
        .filter(|n| !n.contains("-cmd") && !n.starts_with("pre-") && !n.starts_with("post-"));
    own.map(|n| format!("composer run {n}")).collect()
}

fn deno(source: &Source) -> Vec<String> {
    let json = source
        .json("deno.json")
        .or_else(|| source.json("deno.jsonc"));
    let names = json.map(|j| object_keys(&j, "tasks")).unwrap_or_default();
    names.iter().map(|n| format!("deno task {n}")).collect()
}

pub(super) fn commands(source: &Source) -> Vec<String> {
    let mut found = scripts(source);
    found.extend(composer(source));
    found.extend(deno(source));
    found
}

//! Taskfile (go-task): задачи из `tasks:` без внутренних (`internal: true`).

use serde_yaml_ng::Value;

use super::source::{Source, keys};

const FILES: [&str; 5] = [
    "Taskfile.yml",
    "Taskfile.yaml",
    "taskfile.yml",
    "taskfile.yaml",
    "Taskfile.dist.yml",
];

fn internal(task: &Value) -> bool {
    task.get("internal")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

pub(super) fn commands(source: &Source) -> Vec<String> {
    let Some(file) = source.yaml(&FILES) else {
        return Vec::new();
    };
    let Some(tasks) = file.get("tasks").and_then(Value::as_mapping) else {
        return Vec::new();
    };
    let public = tasks.iter().filter(|(_, t)| !internal(t));
    let names: Vec<String> = public
        .filter_map(|(n, _)| n.as_str().map(str::to_owned))
        .collect();
    let runner = &source.project.task_run;
    keys(names.iter().map(String::as_str))
        .iter()
        .map(|n| format!("{runner} {n}"))
        .collect()
}

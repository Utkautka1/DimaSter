//! Docker Compose: общие команды и действия по каждому сервису.

use serde_yaml_ng::Value;

use super::source::{Source, keys};

const FILES: [&str; 4] = [
    "compose.yaml",
    "compose.yml",
    "docker-compose.yaml",
    "docker-compose.yml",
];

// сервисов может быть много: список не должен стать длиннее экрана
const MAX_SERVICES: usize = 10;

pub(super) fn commands(source: &Source) -> Vec<String> {
    let Some(file) = source.yaml(&FILES) else {
        return Vec::new();
    };
    let mut found = ["up -d", "down", "logs -f", "build", "ps"]
        .map(|c| format!("docker compose {c}"))
        .to_vec();
    let services = file.get("services").and_then(Value::as_mapping);
    let names: Vec<String> = services
        .into_iter()
        .flatten()
        .filter_map(|(n, _)| n.as_str().map(str::to_owned))
        .collect();
    for name in keys(names.iter().map(String::as_str))
        .iter()
        .take(MAX_SERVICES)
    {
        found.push(format!("docker compose up -d {name}"));
        found.push(format!("docker compose logs -f {name}"));
        found.push(format!("docker compose restart {name}"));
    }
    found
}

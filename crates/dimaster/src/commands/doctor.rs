//! Диагностика связки DimaSter + DimaSh (`dimaster doctor [--json]`).
//!
//! Проверяет наличие и версии обоих бинарников, актуальность `theme.json`,
//! наличие конфига и истории `dimash` (включая права `0600`), а также активные
//! env-переменные контракта `DIMASTER_SHELL` / `DIMASTER_CAPS`.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::storage::theme_export;

/// Статус отдельной проверки диагностики.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Ok,
    Warn,
    Miss,
}

impl Status {
    const fn label(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Warn => "WARN",
            Self::Miss => "MISS",
        }
    }
}

/// Результат одной проверки.
#[derive(Debug, Clone)]
struct Check {
    name: &'static str,
    status: Status,
    detail: String,
}

/// Запускает диагностику и печатает отчёт в `stdout` (текст или JSON).
pub(crate) fn run(args: &[String]) -> io::Result<()> {
    let as_json = args.iter().any(|a| a == "--json");
    let checks = collect_checks();
    if as_json {
        println!("{}", format_json(&checks));
    } else {
        print!("{}", format_text(&checks));
    }
    Ok(())
}

fn collect_checks() -> Vec<Check> {
    vec![
        check_dimaster(),
        check_dimash(),
        check_theme_json(),
        check_dimash_config(),
        check_dimash_history(),
        check_env_contract(),
    ]
}

fn check_dimaster() -> Check {
    Check {
        name: "dimaster",
        status: Status::Ok,
        detail: env!("CARGO_PKG_VERSION").to_owned(),
    }
}

fn check_dimash() -> Check {
    let Some(path) = find_in_path("dimash") else {
        return Check {
            name: "dimash",
            status: Status::Miss,
            detail: "not found in PATH".to_owned(),
        };
    };
    let version = read_version(&path).unwrap_or_else(|| "unknown".to_owned());
    Check {
        name: "dimash",
        status: Status::Ok,
        detail: format!("{version} ({})", path.display()),
    }
}

fn check_theme_json() -> Check {
    let Some(path) = theme_export::theme_json_path() else {
        return Check {
            name: "theme.json",
            status: Status::Miss,
            detail: "HOME/XDG_STATE_HOME not set".to_owned(),
        };
    };
    match std::fs::read_to_string(&path) {
        Ok(raw) if raw.contains("\"version\": 1") => Check {
            name: "theme.json",
            status: Status::Ok,
            detail: path.display().to_string(),
        },
        Ok(_) => Check {
            name: "theme.json",
            status: Status::Warn,
            detail: format!("unexpected schema ({})", path.display()),
        },
        Err(_) => Check {
            name: "theme.json",
            status: Status::Miss,
            detail: format!("missing ({})", path.display()),
        },
    }
}

fn check_dimash_config() -> Check {
    let Some(path) = xdg_path("XDG_CONFIG_HOME", ".config", "dimash/init.lua") else {
        return Check {
            name: "dimash config",
            status: Status::Miss,
            detail: "HOME not set".to_owned(),
        };
    };
    let (status, detail) = match path.is_file() {
        true => (Status::Ok, path.display().to_string()),
        false => (Status::Warn, format!("not created ({})", path.display())),
    };
    Check {
        name: "dimash config",
        status,
        detail,
    }
}

fn check_dimash_history() -> Check {
    let Some(path) = xdg_path("XDG_DATA_HOME", ".local/share", "dimash/history.jsonl") else {
        return Check {
            name: "dimash history",
            status: Status::Miss,
            detail: "HOME not set".to_owned(),
        };
    };
    let Ok(meta) = std::fs::metadata(&path) else {
        return Check {
            name: "dimash history",
            status: Status::Warn,
            detail: format!("not created ({})", path.display()),
        };
    };
    let mode = meta.permissions().mode() & 0o777;
    let status = if mode == 0o600 {
        Status::Ok
    } else {
        Status::Warn
    };
    Check {
        name: "dimash history",
        status,
        detail: format!("{} (mode {mode:04o})", path.display()),
    }
}

fn check_env_contract() -> Check {
    let term = std::env::var("TERM_PROGRAM").unwrap_or_else(|_| "-".to_owned());
    let shell = std::env::var("DIMASTER_SHELL").unwrap_or_else(|_| "-".to_owned());
    let caps = std::env::var("DIMASTER_CAPS").unwrap_or_else(|_| "-".to_owned());
    let status = if shell == "dimash" {
        Status::Ok
    } else {
        Status::Warn
    };
    Check {
        name: "session env",
        status,
        detail: format!("TERM_PROGRAM={term} DIMASTER_SHELL={shell} DIMASTER_CAPS={caps}"),
    }
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    std::env::split_paths(&path_var)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

fn read_version(bin: &Path) -> Option<String> {
    let out = Command::new(bin).arg("--version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

fn xdg_path(env_key: &str, fallback_rel: &str, tail: &str) -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(env_key) {
        let p = PathBuf::from(dir);
        if !p.as_os_str().is_empty() {
            return Some(p.join(tail));
        }
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(fallback_rel).join(tail))
}

fn format_text(checks: &[Check]) -> String {
    let mut out = String::new();
    for c in checks {
        out.push_str(&format!(
            "[{:<4}] {:<15} {}\n",
            c.status.label(),
            c.name,
            c.detail
        ));
    }
    out
}

fn format_json(checks: &[Check]) -> String {
    let items: Vec<String> = checks
        .iter()
        .map(|c| {
            format!(
                "{{\"name\":{},\"status\":{},\"detail\":{}}}",
                json_escape(c.name),
                json_escape(c.status.label()),
                json_escape(&c.detail)
            )
        })
        .collect();
    format!("{{\"checks\":[{}]}}", items.join(","))
}

fn json_escape(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_json_report_cleanly() {
        let checks = vec![check_dimaster()];
        let raw = format_json(&checks);
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("валидный JSON");
        assert_eq!(parsed["checks"][0]["name"], "dimaster");
        assert_eq!(parsed["checks"][0]["status"], "OK");
    }

    #[test]
    fn formats_text_report_with_status_badges() {
        let text = format_text(&[Check {
            name: "theme.json",
            status: Status::Miss,
            detail: "missing".to_owned(),
        }]);
        assert!(text.contains("[MISS] theme.json"));
    }
}

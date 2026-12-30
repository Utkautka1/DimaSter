//! Детект языков и проектов по маркерным файлам с опциональным чтением версии.

use std::path::Path;
use std::process::Command;

use crate::config::PromptConfig;
use crate::context::Context;
use crate::render::pill;

struct LangSpec {
    name: &'static str,
    files: &'static [&'static str],
    exts: &'static [&'static str],
    version_cmd: &'static [&'static str],
}

const SPECS: &[LangSpec] = &[
    LangSpec {
        name: "rust",
        files: &["Cargo.toml"],
        exts: &["rs"],
        version_cmd: &["rustc", "--version"],
    },
    LangSpec {
        name: "python",
        files: &[
            "pyproject.toml",
            "requirements.txt",
            "Pipfile",
            ".python-version",
        ],
        exts: &["py"],
        version_cmd: &["python3", "--version"],
    },
    LangSpec {
        name: "nodejs",
        files: &["package.json", ".nvmrc", ".node-version"],
        exts: &["js", "ts", "mjs", "cjs"],
        version_cmd: &["node", "--version"],
    },
    LangSpec {
        name: "golang",
        files: &["go.mod", "go.sum"],
        exts: &["go"],
        version_cmd: &["go", "version"],
    },
    LangSpec {
        name: "c",
        files: &["CMakeLists.txt", "Makefile"],
        exts: &["c", "h"],
        version_cmd: &["cc", "--version"],
    },
    LangSpec {
        name: "java",
        files: &["pom.xml", "build.gradle", "build.gradle.kts"],
        exts: &["java"],
        version_cmd: &["java", "-version"],
    },
    LangSpec {
        name: "php",
        files: &["composer.json"],
        exts: &["php"],
        version_cmd: &["php", "--version"],
    },
];

/// Рендерит языковой модуль, если в текущем каталоге найдены его маркеры.
pub fn render_language(name: &str, cfg: &PromptConfig, ctx: &Context) -> String {
    let Some(spec) = SPECS.iter().find(|s| s.name == name) else {
        return String::new();
    };
    let Some(lang) = cfg.languages.get(name) else {
        return String::new();
    };
    if !lang.style.enabled || !matches_dir(&ctx.cwd, spec) {
        return String::new();
    }
    let text = if lang.detect_version {
        read_version(spec.version_cmd).unwrap_or_else(|| name.to_owned())
    } else {
        name.to_owned()
    };
    pill::render_pill(
        &lang.style,
        &text,
        &cfg.left_cap,
        &cfg.right_cap,
        &cfg.separator,
        ctx.shell,
    )
}

fn matches_dir(cwd: &Path, spec: &LangSpec) -> bool {
    if spec.files.iter().any(|f| cwd.join(f).exists()) {
        return true;
    }
    let Ok(entries) = std::fs::read_dir(cwd) else {
        return false;
    };
    entries.flatten().any(|entry| {
        entry
            .path()
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| spec.exts.contains(&ext))
    })
}

fn read_version(cmd: &[&str]) -> Option<String> {
    let (bin, args) = cmd.split_first()?;
    let out = Command::new(bin).args(args).output().ok()?;
    let raw = if out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stderr)
    } else {
        String::from_utf8_lossy(&out.stdout)
    };
    extract_semver(raw.lines().next()?)
}

/// Извлекает первый токен вида `1.2.3` (или `1.2`) и нормализует префикс `v`.
pub fn extract_semver(line: &str) -> Option<String> {
    for raw in line.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '"')) {
        let token = raw.trim_start_matches("go").trim_start_matches('v');
        let mut parts = token.split('.');
        let major = parts.next().unwrap_or("");
        let minor = parts.next().unwrap_or("");
        if !major.is_empty()
            && !minor.is_empty()
            && major.bytes().all(|b| b.is_ascii_digit())
            && minor.bytes().all(|b| b.is_ascii_digit())
        {
            return Some(format!("v{token}"));
        }
    }
    None
}

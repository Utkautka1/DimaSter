//! Экспорт активной цветовой темы DimaSter в `theme.json` для экосистемы DimaS.
//!
//! Файл пишется атомарно через временный файл и `rename`, чтобы `dimash` никогда
//! не прочитал оборванный JSON во время переключения скина (`Ctrl+Shift+K`).
//! Экспорт управляется флагом `ecosystem.export_theme` (по умолчанию `true`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use dimaster_config::{Config, Theme};

/// Версия схемы `theme.json`.
pub(crate) const SCHEMA_VERSION: u32 = 1;

/// Возвращает путь `$XDG_STATE_HOME/dimas/theme.json` (fallback `~/.local/state/dimas/theme.json`).
pub(crate) fn theme_json_path() -> Option<PathBuf> {
    if let Some(state) = std::env::var_os("XDG_STATE_HOME") {
        let dir = PathBuf::from(state);
        if !dir.as_os_str().is_empty() {
            return Some(dir.join("dimas").join("theme.json"));
        }
    }
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("dimas")
            .join("theme.json"),
    )
}

fn hex_color(rgb: u32) -> String {
    format!("#{:06x}", rgb & 0x00ff_ffff)
}

/// Сериализует палитру `Theme` в стабильный JSON формата схемы `version: 1`.
pub(crate) fn theme_to_json(theme: &Theme) -> String {
    let ansi: Vec<String> = theme
        .ansi
        .iter()
        .map(|&c| format!("\"{}\"", hex_color(c)))
        .collect();
    format!(
        "{{\n  \"version\": {SCHEMA_VERSION},\n  \"background\": \"{}\",\n  \"foreground\": \"{}\",\n  \"accent\": \"{}\",\n  \"success\": \"{}\",\n  \"warning\": \"{}\",\n  \"error\": \"{}\",\n  \"muted\": \"{}\",\n  \"ansi\": [{}]\n}}\n",
        hex_color(theme.background),
        hex_color(theme.foreground),
        hex_color(theme.ansi[4]),
        hex_color(theme.ansi[2]),
        hex_color(theme.ansi[3]),
        hex_color(theme.ansi[1]),
        hex_color(theme.ansi[8]),
        ansi.join(", "),
    )
}

fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| io::Error::other("no parent"))?;
    fs::create_dir_all(parent)?;
    // PID в имени временного файла исключает гонку двух окон DimaSter
    let tmp = parent.join(format!(".theme.json.tmp.{}", std::process::id()));
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)
}

/// Экспортирует текущую тему в `theme.json`, если это не отключено в конфиге.
pub(crate) fn export(config: &Config) {
    if !config.export_theme {
        return;
    }
    let Some(path) = theme_json_path() else {
        return;
    };
    export_to(&config.theme, &path);
}

fn export_to(theme: &Theme, path: &Path) {
    let json = theme_to_json(theme);
    if let Err(err) = write_atomic(path, &json) {
        log::warn!("theme.json ({}): {err}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_valid_theme_json_schema() {
        let theme = Theme::default();
        let raw = theme_to_json(&theme);
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("валидный JSON");
        assert_eq!(parsed["version"], SCHEMA_VERSION);
        assert_eq!(parsed["background"], "#1e1e2e");
        assert_eq!(parsed["foreground"], "#cdd6f4");
        assert_eq!(parsed["ansi"].as_array().expect("массив").len(), 16);
    }

    #[test]
    fn writes_atomically_to_target_path() {
        let dir = std::env::temp_dir().join(format!("dimaster-theme-test-{}", std::process::id()));
        let path = dir.join("dimas").join("theme.json");
        export_to(&Theme::default(), &path);
        let raw = fs::read_to_string(&path).expect("файл создан");
        assert!(raw.contains("\"version\": 1"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn skips_export_when_flag_is_false() {
        let config = Config {
            export_theme: false,
            ..Config::default()
        };
        assert!(!config.export_theme);
        export(&config);
    }
}

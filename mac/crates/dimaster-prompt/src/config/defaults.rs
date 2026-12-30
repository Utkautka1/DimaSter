//! Значения по умолчанию для нативного приглашения (стиль DimaSter).

use std::collections::HashMap;

use dimaster_config::Theme;

use super::{
    CharacterConfig, DirectoryConfig, GitStatusSymbols, LanguageConfig, ModuleStyle, PromptConfig,
};

/// Шаблон строки приглашения по умолчанию.
pub const DEFAULT_FORMAT: &str = "\
$username$directory$git_branch$git_status\
$c$rust$golang$nodejs$php$java$python\
$cmd_duration$status$time\n$character";

/// Формирует `#rrggbb` из packed RGB-значения темы.
pub fn hex(color: u32) -> String {
    format!("#{:06x}", color & 0x00ff_ffff)
}

/// Создаёт дефолтный `PromptConfig`, окрашенный под переданную тему.
pub fn default_config(theme: &Theme) -> PromptConfig {
    let (accent, blue, pink) = (hex(theme.ansi[5]), hex(theme.ansi[4]), hex(theme.ansi[6]));
    let (red, yellow) = (hex(theme.ansi[1]), hex(theme.ansi[3]));
    let (dark, fg) = (hex(theme.background), hex(theme.foreground));
    let mut cfg = base_config(&dark, &fg, &accent, &blue, &red);
    cfg.languages = default_languages(&pink, &dark);
    cfg.cmd_duration = pill(&yellow, &dark, false, "\u{f252} ");
    cfg
}

fn base_config(dark: &str, fg: &str, accent: &str, blue: &str, red: &str) -> PromptConfig {
    PromptConfig {
        enabled: true,
        format: DEFAULT_FORMAT.to_owned(),
        add_newline: true,
        line_break: true,
        left_cap: "\u{e0b6}".to_owned(),
        right_cap: "\u{e0b4}".to_owned(),
        separator: " ".to_owned(),
        username: pill(accent, dark, true, "\u{f007} "),
        username_root: pill(red, dark, true, "\u{f007} "),
        username_show_always: true,
        directory: default_directory(dark, fg),
        git_branch: pill(blue, dark, false, "\u{f02a2} "),
        git_status: pill(blue, dark, false, ""),
        git_symbols: default_git_symbols(),
        languages: HashMap::new(),
        cmd_duration: pill(dark, fg, false, "\u{f252} "),
        cmd_duration_min_ms: 2_000,
        status: pill(red, dark, true, "\u{f00d} "),
        time: pill(dark, accent, false, "\u{f1452} "),
        character: default_character(accent, red),
        extra_segments: Vec::new(),
    }
}

fn pill(bg: &str, fg: &str, bold: bool, symbol: &str) -> ModuleStyle {
    ModuleStyle {
        enabled: true,
        bg: bg.to_owned(),
        fg: fg.to_owned(),
        bold,
        symbol: symbol.to_owned(),
    }
}

fn default_directory(bg: &str, fg: &str) -> DirectoryConfig {
    let mut substitutions = HashMap::new();
    substitutions.insert("Documents".to_owned(), "\u{f0219} ".to_owned());
    substitutions.insert("Downloads".to_owned(), "\u{f1462} ".to_owned());
    substitutions.insert("Music".to_owned(), "\u{f075a} ".to_owned());
    substitutions.insert("Pictures".to_owned(), "\u{f064f} ".to_owned());
    DirectoryConfig {
        style: pill(bg, fg, false, ""),
        truncation_length: 3,
        truncation_symbol: "…/".to_owned(),
        substitutions,
    }
}

fn default_git_symbols() -> GitStatusSymbols {
    GitStatusSymbols {
        conflicted: "=".to_owned(),
        ahead: "⇡".to_owned(),
        behind: "⇣".to_owned(),
        diverged: "⇕".to_owned(),
        modified: "!".to_owned(),
        untracked: "?".to_owned(),
        staged: "+".to_owned(),
        deleted: "✘".to_owned(),
        renamed: "»".to_owned(),
        stashed: "$".to_owned(),
    }
}

fn default_languages(bg: &str, fg: &str) -> HashMap<String, LanguageConfig> {
    let items = [
        ("c", "C "),
        ("rust", "🦀 "),
        ("golang", "🐹 "),
        ("nodejs", "\u{f0399} "),
        ("php", "🐘 "),
        ("java", "☕ "),
        ("python", "\u{f0320} "),
    ];
    items
        .into_iter()
        .map(|(name, sym)| {
            let lang = LanguageConfig {
                style: pill(bg, fg, false, sym),
                detect_version: true,
            };
            (name.to_owned(), lang)
        })
        .collect()
}

fn default_character(ok_fg: &str, err_fg: &str) -> CharacterConfig {
    CharacterConfig {
        enabled: true,
        success_symbol: "➜ ".to_owned(),
        success_fg: ok_fg.to_owned(),
        error_symbol: "➜ ".to_owned(),
        error_fg: err_fg.to_owned(),
    }
}

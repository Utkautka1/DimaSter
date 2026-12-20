//! Интеграционные unit-тесты нативного приглашения `dimaster-prompt`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use dimaster_config::Theme;
use dimaster_prompt::config::{defaults, lua, starship};
use dimaster_prompt::modules::{git, identity, languages};
use dimaster_prompt::{Context, ShellKind, init_script, render_prompt};

fn test_context(cwd: &str) -> Context {
    Context {
        cwd: PathBuf::from(cwd),
        home: Some(PathBuf::from("/home/u")),
        user: "u".to_owned(),
        exit_code: 0,
        duration_ms: None,
        shell: ShellKind::Plain,
        theme: Theme::default(),
        time_override: Some("13:20".to_owned()),
        env: HashMap::new(),
    }
}

#[test]
fn directory_truncates_and_substitutes() {
    let cfg = defaults::default_config(&Theme::default());
    let home = Path::new("/home/u");
    let got = identity::format_path(
        Path::new("/home/u/a/b/c/terminal"),
        Some(home),
        &cfg.directory,
    );
    assert_eq!(got, "…/b/c/terminal");

    let sub = identity::format_path(Path::new("/home/u/Downloads"), Some(home), &cfg.directory);
    assert_eq!(sub, "~/\u{f1462} ");
}

#[test]
fn git_porcelain_and_symbols_match_starship() {
    let sample = "## main...origin/main [ahead 2, behind 1]\n M src/lib.rs\n?? notes.txt\n";
    let status = git::parse_porcelain(sample);
    assert_eq!(status.branch.as_deref(), Some("main"));
    assert!(status.modified);
    assert!(status.untracked);
    assert_eq!(status.ahead, 2);
    assert_eq!(status.behind, 1);

    let cfg = defaults::default_config(&Theme::default());
    assert_eq!(git::format_status(&status, &cfg.git_symbols, false), "!?⇕");
}

#[test]
fn lua_config_overrides_git_symbols_and_theme() {
    let mut cfg = defaults::default_config(&Theme::default());
    let script = r#"
        return function(theme)
            return {
                format = "$username$git_status$time\n$character",
                username = { bg = theme.ansi[2], fg = theme.bg, bold = false },
                git_symbols = { modified = "*", untracked = "+" },
            }
        end
    "#;
    lua::apply_lua(&mut cfg, script, &Theme::default()).unwrap();
    assert_eq!(cfg.git_symbols.modified, "*");
    assert_eq!(cfg.git_symbols.untracked, "+");
    assert_eq!(cfg.format, "$username$git_status$time\n$character");
}

#[test]
fn starship_toml_fallback_applies_styles() {
    let mut cfg = defaults::default_config(&Theme::default());
    let toml_text = r#"
format = "$username$directory\n$character"
[username]
style_user = "bg:#cba6f7 fg:#11111b bold"
[directory]
truncation_length = 2
truncation_symbol = "…/"
"#;
    starship::apply_toml(&mut cfg, toml_text);
    assert_eq!(cfg.username.bg, "#cba6f7");
    assert_eq!(cfg.username.fg, "#11111b");
    assert!(cfg.username.bold);
    assert_eq!(cfg.directory.truncation_length, 2);
}

#[test]
fn extract_semver_handles_common_runtimes() {
    assert_eq!(
        languages::extract_semver("rustc 1.100.1 (abcd 2026-12-01)"),
        Some("v1.100.1".to_owned())
    );
    assert_eq!(
        languages::extract_semver("go version go1.24.2 linux/amd64"),
        Some("v1.24.2".to_owned())
    );
    assert_eq!(
        languages::extract_semver("v22.11.0"),
        Some("v22.11.0".to_owned())
    );
}

#[test]
fn render_prompt_includes_duration_and_exit_status() {
    let cfg = defaults::default_config(&Theme::default());
    let mut ctx = test_context("/home/u");
    ctx.exit_code = 127;
    ctx.duration_ms = Some(3_400);
    let rendered = render_prompt(&cfg, &ctx);
    assert!(rendered.contains("127"));
    assert!(rendered.contains("3s"));
    assert!(rendered.contains("13:20"));
}

#[test]
fn render_prompt_respects_add_newline() {
    let mut cfg = defaults::default_config(&Theme::default());
    let ctx = test_context("/home/u");
    assert!(render_prompt(&cfg, &ctx).starts_with('\n'));
    cfg.add_newline = false;
    assert!(!render_prompt(&cfg, &ctx).starts_with('\n'));
}

#[test]
fn lua_can_disable_prompt_or_replace_render() {
    let mut cfg = defaults::default_config(&Theme::default());
    let ctx = test_context("/home/u");
    lua::apply_lua(&mut cfg, "return { enabled = false }", &Theme::default()).unwrap();
    assert!(!cfg.enabled);
    assert_eq!(render_prompt(&cfg, &ctx), "");

    let custom = r#"
        return {
            render = function(ctx, theme)
                return ctx.user .. "@" .. ctx.time .. ":" .. theme.ansi[2]
            end
        }
    "#;
    let out = lua::eval_custom_render(custom, &ctx, &Theme::default()).unwrap();
    assert!(out.starts_with("u@13:20:#"));
}

#[test]
fn shell_init_scripts_contain_hooks() {
    assert!(init_script(ShellKind::Zsh, "/usr/bin/dimaster").contains("add-zsh-hook"));
    assert!(init_script(ShellKind::Bash, "/usr/bin/dimaster").contains("PROMPT_COMMAND"));
    assert!(init_script(ShellKind::Fish, "/usr/bin/dimaster").contains("function fish_prompt"));
}

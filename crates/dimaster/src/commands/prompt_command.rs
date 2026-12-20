//! `dimaster prompt`: нативное приглашение командной строки и shell-init.

use std::io::{self, Write};

use dimaster_config::Config;
use dimaster_prompt::{Context, ShellKind, init_script, load_config, render_prompt};

/// Обрабатывает подкоманду `dimaster prompt [init <shell> | --shell <s> --status <n> --duration <ms>]`.
pub(crate) fn run(config: &Config, args: &[String]) -> io::Result<()> {
    if let Some((first, rest)) = args.split_first()
        && first == "init"
    {
        return run_init(config, rest);
    }
    let prompt_cfg = load_config(&config.theme);
    if !prompt_cfg.enabled {
        return Ok(());
    }
    let (shell, exit_code, duration_ms) = parse_flags(args)?;
    let mut ctx = Context::from_env(config.theme.clone(), shell);
    ctx.exit_code = exit_code;
    ctx.duration_ms = duration_ms;
    let output =
        custom_lua_render(&ctx, &config.theme).unwrap_or_else(|| render_prompt(&prompt_cfg, &ctx));
    let mut stdout = io::stdout().lock();
    stdout.write_all(output.as_bytes())?;
    stdout.flush()
}

fn custom_lua_render(ctx: &Context, theme: &dimaster_config::Theme) -> Option<String> {
    let dir = dimaster_config::config_dir()?;
    let path = dimaster_config::resolve_config_file(&dir, "ui/prompt.lua", "prompt.lua")?;
    let source = std::fs::read_to_string(path).ok()?;
    dimaster_prompt::config::lua::eval_custom_render(&source, ctx, theme)
}

fn run_init(config: &Config, args: &[String]) -> io::Result<()> {
    if !load_config(&config.theme).enabled {
        return Ok(());
    }
    let name = args.first().map_or("zsh", String::as_str);
    let shell = ShellKind::parse(name)
        .ok_or_else(|| io::Error::other(format!("неизвестная оболочка: {name}")))?;
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok())
        .unwrap_or_else(|| "dimaster".to_owned());
    print!("{}", init_script(shell, &exe));
    Ok(())
}

fn parse_flags(args: &[String]) -> io::Result<(ShellKind, i32, Option<u64>)> {
    let mut shell = ShellKind::Zsh;
    let mut status = 0;
    let mut duration = None;
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "--shell" | "-s" => shell = parse_shell_arg(args.get(idx + 1))?,
            "--status" => status = parse_i32_arg(args.get(idx + 1))?,
            "--duration" => duration = Some(parse_u64_arg(args.get(idx + 1))?),
            other => return Err(io::Error::other(format!("неизвестный флаг: {other}"))),
        }
        idx += 2;
    }
    Ok((shell, status, duration))
}

fn parse_shell_arg(value: Option<&String>) -> io::Result<ShellKind> {
    let raw = value.ok_or_else(|| io::Error::other("ожидалось имя оболочки после --shell"))?;
    ShellKind::parse(raw).ok_or_else(|| io::Error::other(format!("неизвестная оболочка: {raw}")))
}

fn parse_i32_arg(value: Option<&String>) -> io::Result<i32> {
    let raw = value.ok_or_else(|| io::Error::other("ожидалось число после --status"))?;
    raw.parse::<i32>()
        .map_err(|_| io::Error::other(format!("некорректный --status: {raw}")))
}

fn parse_u64_arg(value: Option<&String>) -> io::Result<u64> {
    let raw = value.ok_or_else(|| io::Error::other("ожидалось число после --duration"))?;
    raw.parse::<u64>()
        .map_err(|_| io::Error::other(format!("некорректный --duration: {raw}")))
}

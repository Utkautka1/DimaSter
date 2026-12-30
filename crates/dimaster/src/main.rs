//! DimaSter: без аргументов открывает окно с shell пользователя.

mod app;
mod assist;
mod commands;
mod input;
mod integration;
mod modes;
mod platform;
mod project;
mod storage;
mod ui;

use dimaster_i18n::tr;
use std::error::Error;
use std::process::ExitCode;

use dimaster_config::Config;

const USAGE: &str = "использование: dimaster [--class|--app-id имя] [--title|-T текст] [--working-directory|-D путь] [--font имя] [--font-size pt] [--fullscreen|-F] [--hold] [--version|-V] [-e|-- команда...] [--headless команда...] [--setup] [icat файл...] [fetch [--logo картинка]] [view [-f формат] [--separator знак] [--no-header] [--remote] [--send команда] файл...] [docker] [top] [doctor [--json]] [prompt [init zsh|bash|fish]] [ctl команда] [ssh-terminfo хост]";

fn main() -> ExitCode {
    // wgpu слишком подробен на info, поэтому по умолчанию только предупреждения
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    upgrade_config();
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn upgrade_config() {
    let Some(directory) = dimaster_config::config_dir() else {
        return;
    };
    if let Err(e) = dimaster_config::migrate(&directory) {
        log::warn!("{}: {e}", directory.display());
    }
}

// при первом запуске перед shell показывается мастер настройки
fn first_command(config: &Config) -> Vec<String> {
    let shell = storage::settings::shell(config);
    let missing = storage::settings::config_path().is_some_and(|p| !p.exists());
    match std::env::current_exe()
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok())
    {
        Some(exe) if missing => [vec![exe, "--setup".to_owned()], shell].concat(),
        _ => shell,
    }
}

fn print_headless(command: &[String], term: &str) -> Result<(), Box<dyn Error>> {
    println!("{}", app::headless::run(command, term)?);
    Ok(())
}

fn is_tool(word: &str) -> bool {
    let known = [
        "jump",
        "trash",
        "unpack",
        "pack",
        "disks",
        "usage",
        "processes",
        "top",
        "mon",
        "doctor",
        "prompt",
        "history",
        "list",
        "show",
        "changes",
        "examples",
        "find",
        "search",
        "tree",
    ];
    known.contains(&word)
}

fn check_tool_enabled(word: &str, config: &dimaster_config::Config) -> std::io::Result<()> {
    let disabled = match word {
        "unpack" | "pack" | "trash" | "disks" | "usage" | "processes" => !config.tools.enabled,
        "list" | "changes" | "examples" | "find" | "search" | "tree" | "show" => {
            !config.files.enabled
        }
        "top" | "mon" => !config.monitor.enabled,
        _ => false,
    };
    if disabled {
        return Err(std::io::Error::other(tr("команда выключена в Lua-конфиге")));
    }
    Ok(())
}

// помощники shell: переход по папкам, корзина и архивы
fn tool(word: &str, rest: &[String], config: &dimaster_config::Config) -> std::io::Result<()> {
    check_tool_enabled(word, config)?;
    match word {
        "jump" if !rest.is_empty() => commands::jump::run(rest),
        "unpack" if !rest.is_empty() => commands::archive::unpack(&config.tools, rest),
        "pack" => commands::archive::pack(&config.tools, rest),
        "trash" => commands::trash::run(&config.tools.trash_dir, rest),
        "list" => commands::pretty::list::run(&config.files, rest),
        "changes" => commands::pretty::diff::run(&config.files, rest),
        "examples" => commands::examples::run(&config.files, rest),
        "find" | "search" | "tree" => commands::explore::run(&config.files, word, rest),
        "show" if !rest.is_empty() => commands::pretty::show::run(&config.files, rest),
        "disks" => commands::system_tools::disks::run(&config.tools),
        "usage" => commands::system_tools::usage::run(&config.tools, rest),
        "processes" => commands::system_tools::processes::run(&config.tools, rest),
        "top" | "mon" if rest.is_empty() => commands::top_command::run(config),
        "doctor" => commands::doctor::run(rest),
        "prompt" => commands::prompt_command::run(config, rest),
        "history" => commands::history_command::run(config, rest),
        _ => Err(std::io::Error::other(tr(USAGE))),
    }
}

fn other(word: &str, rest: &[String]) -> Result<(), Box<dyn Error>> {
    match word {
        "help" | "--help" | "-h" => {
            println!("{}", tr(USAGE));
            Ok(())
        }
        "view" => commands::view_command::run(rest),
        "docker" if rest.is_empty() => commands::docker_command::run(),
        _ => Err(tr(USAGE).into()),
    }
}

fn dispatch(
    args: Vec<String>,
    config: Config,
    flags: app::cli::LaunchFlags,
) -> Result<(), Box<dyn Error>> {
    match args.split_first() {
        None => {
            storage::theme_export::export(&config);
            app::run(first_command(&config), config, true, flags)
        }
        Some((flag, command)) if (flag == "-e" || flag == "--") && !command.is_empty() => {
            app::run(command.to_vec(), config, false, flags)
        }
        Some((flag, command)) if flag == "--headless" && !command.is_empty() => {
            print_headless(command, &config.term)
        }
        Some((flag, then)) if flag == "--setup" => Ok(app::setup::run(then)?),
        Some((word, files)) if word == "icat" && !files.is_empty() => {
            Ok(commands::icat::run(files)?)
        }
        Some((word, host)) if word == "ssh-terminfo" && !host.is_empty() => {
            Ok(integration::terminfo::push_over_ssh(host)?)
        }
        Some((word, request)) if word == "ctl" => Ok(integration::remote::client(request)?),
        Some((word, options)) if word == "fetch" => Ok(commands::fetch::run(options)?),
        Some((word, rest)) if is_tool(word) => Ok(tool(word, rest, &config)?),
        Some((word, rest)) => other(word, rest),
    }
}

fn run(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    // ошибки самого конфига показываются на языке системы
    dimaster_i18n::set_language("auto", Vec::new());
    let mut config = storage::settings::read_or_default();
    storage::settings::set_language(&config);
    let (flags, args) = app::cli::parse(args);
    if flags.version {
        println!("dimaster {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if let Some(class) = &flags.class {
        app::set_class(class);
    }
    flags.apply_to(&mut config);
    dispatch(args, config, flags)
}

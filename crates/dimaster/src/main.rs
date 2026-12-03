//! DimaSter: без аргументов открывает окно с shell пользователя.

mod access;
mod actions;
mod animate;
mod app;
mod archive;
mod autopair;
mod backup;
mod bar;
mod binds;
mod canvas;
mod choice;
mod chrome;
mod clipboard;
mod complete;
mod config_files;
mod config_watch;
mod desktop;
mod docker_command;
mod error_block;
mod examples;
mod explore;
mod fetch;
mod fetch_random;
mod fetch_view;
mod fit;
mod flags;
mod guard_submit;
mod headless;
mod help;
mod history_store;
mod host;
mod icat;
mod icons;
mod input;
mod integration;
mod jump;
mod keymap;
mod keys;
mod launcher;
mod minimap;
mod modes;
mod mouse;
mod native;
mod notice;
mod overlay;
mod palette_menu;
mod panels;
mod paste_guard;
mod photos;
mod plugin_runtime;
mod pointer;
mod presentation;
mod pretty;
mod project;
mod prompt;
mod reload;
mod remote;
mod restore;
mod scene;
mod scenery;
mod scrollbar;
mod select;
mod sensors;
mod session;
mod settings;
mod settings_menu;
mod setup;
mod shared;
mod shell_history;
mod signals;
mod skins;
mod smart;
mod sources;
mod status;
mod store;
mod syntax;
mod system;
mod system_tools;
mod terminfo;
mod top_command;
mod trash;
mod view;
mod view_command;
mod view_output;

use dimaster_i18n::tr;
use std::error::Error;
use std::process::ExitCode;

use dimaster_config::Config;

const USAGE: &str = "использование: dimaster [--class имя] [-e команда...] [--headless команда...] [--setup] [icat файл...] [fetch [--logo картинка]] [view [-f формат] [--separator знак] [--no-header] [--remote] [--send команда] файл...] [docker] [top] [ctl команда] [ssh-terminfo хост]";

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
    let shell = settings::shell(config);
    let missing = settings::config_path().is_some_and(|p| !p.exists());
    match std::env::current_exe()
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok())
    {
        Some(exe) if missing => [vec![exe, "--setup".to_owned()], shell].concat(),
        _ => shell,
    }
}

// `--class имя` перед остальным: свой app_id для правил композитора
fn take_class(args: Vec<String>) -> Vec<String> {
    match args.as_slice() {
        [flag, class, rest @ ..] if flag == "--class" => {
            app::set_class(class);
            rest.to_vec()
        }
        _ => args,
    }
}

fn print_headless(command: &[String], term: &str) -> Result<(), Box<dyn Error>> {
    println!("{}", headless::run(command, term)?);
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

// помощники shell: переход по папкам, корзина и архивы
fn tool(word: &str, rest: &[String], config: &dimaster_config::Config) -> std::io::Result<()> {
    match word {
        "jump" if !rest.is_empty() => jump::run(rest),
        "unpack" if !rest.is_empty() => archive::unpack(&config.tools, rest),
        "pack" => archive::pack(&config.tools, rest),
        "trash" => trash::run(&config.tools.trash_dir, rest),
        "list" => pretty::list::run(&config.files, rest),
        "changes" => pretty::diff::run(&config.files, rest),
        "examples" => examples::run(&config.files, rest),
        "find" | "search" | "tree" => explore::run(&config.files, word, rest),
        "show" if !rest.is_empty() => pretty::show::run(&config.files, rest),
        "disks" => system_tools::disks::run(&config.tools),
        "usage" => system_tools::usage::run(&config.tools, rest),
        "processes" => system_tools::processes::run(&config.tools, rest),
        "top" | "mon" if rest.is_empty() => top_command::run(config),
        _ => Err(std::io::Error::other(tr(USAGE))),
    }
}

fn other(word: &str, rest: &[String]) -> Result<(), Box<dyn Error>> {
    match word {
        "help" | "--help" | "-h" => {
            println!("{}", tr(USAGE));
            Ok(())
        }
        "view" => view_command::run(rest),
        "docker" if rest.is_empty() => docker_command::run(),
        _ => Err(tr(USAGE).into()),
    }
}

fn run(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    // ошибки самого конфига показываются на языке системы
    dimaster_i18n::set_language("auto", Vec::new());
    let config = settings::read_or_default();
    settings::set_language(&config);
    let args = take_class(args);
    match args.split_first() {
        None => app::run(first_command(&config), config, true),
        Some((flag, command)) if flag == "-e" && !command.is_empty() => {
            app::run(command.to_vec(), config, false)
        }
        Some((flag, command)) if flag == "--headless" && !command.is_empty() => {
            print_headless(command, &config.term)
        }
        Some((flag, then)) if flag == "--setup" => Ok(setup::run(then)?),
        Some((word, files)) if word == "icat" && !files.is_empty() => Ok(icat::run(files)?),
        Some((word, host)) if word == "ssh-terminfo" && !host.is_empty() => {
            Ok(terminfo::push_over_ssh(host)?)
        }
        Some((word, request)) if word == "ctl" => Ok(remote::client(request)?),
        Some((word, options)) if word == "fetch" => Ok(fetch::run(options)?),
        Some((word, rest)) if is_tool(word) => Ok(tool(word, rest, &config)?),
        Some((word, rest)) => other(word, rest),
    }
}

//! `dimaster history`: нативный аналог Atuin (поиск, запись, импорт, статистика, init).

use std::io;
use std::path::PathBuf;

use dimaster_config::Config;
use dimaster_history::store::import::{import_atuin, import_zsh_history};
use dimaster_history::{
    FilterMode, NewEntry, Selection, ShellKind, Store, default_db_path, format, load_config,
    run_tui,
};

/// Точка входа подкоманды `dimaster history [search|record|import|init|stats]`.
pub(crate) fn run(config: &Config, args: &[String]) -> io::Result<()> {
    let (sub, rest) = match args.split_first() {
        Some((head, tail)) => (head.as_str(), tail),
        None => ("search", args),
    };
    let cfg = load_config(&config.theme);
    if !cfg.enabled {
        return Ok(());
    }
    match sub {
        "init" => run_init(&cfg, rest),
        "record" => run_record(&cfg, rest),
        "import" => run_import(&cfg, rest),
        "dedupe" => run_dedupe(&cfg),
        "stats" => run_stats(&cfg),
        "search" => run_search(cfg, rest),
        other => Err(io::Error::other(format!(
            "неизвестная подкоманда history: {other}"
        ))),
    }
}

fn open_store(cfg: &dimaster_history::HistoryConfig) -> io::Result<Store> {
    let path = cfg
        .db_path
        .as_ref()
        .map(PathBuf::from)
        .or_else(default_db_path)
        .ok_or_else(|| io::Error::other("не задан HOME"))?;
    Store::open(&path).map_err(|e| io::Error::other(e.to_string()))
}

fn current_host() -> String {
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_owned());
    let host = std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .unwrap_or_else(|| "localhost".to_owned());
    format!("{user}@{host}")
}

fn run_init(cfg: &dimaster_history::HistoryConfig, args: &[String]) -> io::Result<()> {
    let name = args.first().map_or("zsh", String::as_str);
    let shell = ShellKind::parse(name)
        .ok_or_else(|| io::Error::other(format!("неизвестная оболочка: {name}")))?;
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok())
        .unwrap_or_else(|| "dimaster".to_owned());
    print!(
        "{}",
        dimaster_history::shell::init_script_with(shell, &exe, cfg.up_arrow)
    );
    Ok(())
}

fn run_search(mut cfg: dimaster_history::HistoryConfig, args: &[String]) -> io::Result<()> {
    let query = flag_value(args, "--query").unwrap_or_default();
    let session = flag_value(args, "--session").unwrap_or_default();
    if let Some(raw) = flag_value(args, "--filter")
        && let Some(mode) = FilterMode::parse(&raw)
    {
        cfg.filter_mode = mode;
    }
    let cwd = std::env::current_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let store = open_store(&cfg)?;
    match run_tui(&cfg, &store, current_host(), session, cwd, query)? {
        Selection::Run(cmd) => println!("__DIMASTER_RUN__:{cmd}"),
        Selection::Edit(cmd) => println!("__DIMASTER_EDIT__:{cmd}"),
        Selection::Cancel => {}
    }
    Ok(())
}

fn run_record(cfg: &dimaster_history::HistoryConfig, args: &[String]) -> io::Result<()> {
    let command = flag_value(args, "--cmd").unwrap_or_default();
    if command.trim().is_empty() || !cfg.allows_record(&command) {
        return Ok(());
    }
    let entry = build_entry(command, args, cfg.max_output_bytes);
    open_store(cfg)?
        .record(&entry)
        .map(|_| ())
        .map_err(|e| io::Error::other(e.to_string()))
}

fn build_entry(command: String, args: &[String], max_output: usize) -> NewEntry {
    let mut output = flag_value(args, "--output");
    if let Some(text) = &mut output
        && text.len() > max_output
    {
        text.truncate(text.floor_char_boundary(max_output));
    }
    NewEntry {
        timestamp: format::now_secs(),
        duration_ms: parse_num(args, "--duration"),
        exit_code: parse_num(args, "--exit") as i32,
        command,
        cwd: flag_value(args, "--cwd").unwrap_or_default(),
        session: flag_value(args, "--session").unwrap_or_default(),
        hostname: current_host(),
        shell: flag_value(args, "--shell").unwrap_or_else(|| "zsh".to_owned()),
        output,
    }
}

fn parse_num(args: &[String], flag: &str) -> i64 {
    flag_value(args, flag)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

fn run_import(cfg: &dimaster_history::HistoryConfig, args: &[String]) -> io::Result<()> {
    let store = open_store(cfg)?;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let atuin = flag_value(args, "--atuin").map(PathBuf::from).or_else(|| {
        home.as_ref()
            .map(|h| h.join(".local/share/atuin/history.db"))
    });
    let zsh = flag_value(args, "--zsh")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".zsh_history")));
    if let Some(p) = atuin.filter(|p| p.is_file()) {
        let n = import_atuin(&store, &p).map_err(|e| io::Error::other(e.to_string()))?;
        println!("Импортировано из Atuin ({}): {n}", p.display());
    }
    if let Some(p) = zsh.filter(|p| p.is_file()) {
        let n = import_zsh_history(&store, &p, &current_host())?;
        println!("Импортировано из zsh_history ({}): {n}", p.display());
    }
    Ok(())
}

fn run_dedupe(cfg: &dimaster_history::HistoryConfig) -> io::Result<()> {
    let store = open_store(cfg)?;
    let removed = store
        .dedupe_and_normalize()
        .map_err(|e| io::Error::other(e.to_string()))?;
    println!("Удалено дубликатов: {removed} (host:user -> user@host нормализованы)");
    Ok(())
}

fn run_stats(cfg: &dimaster_history::HistoryConfig) -> io::Result<()> {
    let store = open_store(cfg)?;
    let s = store
        .stats(15)
        .map_err(|e| io::Error::other(e.to_string()))?;
    println!(
        "Всего: {}  |  Уникальных: {}  |  Успешных: {}",
        s.total, s.unique_commands, s.succeeded
    );
    for (cmd, cnt) in s.top_commands {
        println!("  {cnt:>5}  {cmd}");
    }
    Ok(())
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    let pos = args.iter().position(|a| a == name)?;
    args.get(pos + 1).cloned()
}

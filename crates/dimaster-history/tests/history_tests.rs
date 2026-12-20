//! Интеграционные тесты `dimaster-history`.

use dimaster_config::Theme;
use dimaster_history::config::lua;
use dimaster_history::store::{QueryScope, import};
use dimaster_history::{
    FilterMode, HistoryConfig, ListOrder, NewEntry, SearchMode, ShellKind, Store, format,
    init_script,
};

fn sample_entry(ts: i64, cmd: &str, cwd: &str, exit_code: i32, session: &str) -> NewEntry {
    NewEntry {
        timestamp: ts,
        duration_ms: 42,
        exit_code,
        command: cmd.to_owned(),
        cwd: cwd.to_owned(),
        session: session.to_owned(),
        hostname: "u@utka".to_owned(),
        shell: "zsh".to_owned(),
        output: Some("ok\nline2".to_owned()),
    }
}

#[test]
fn global_search_returns_all_entries() {
    let store = Store::open_memory().unwrap();
    store
        .record(&sample_entry(100, "git status", "/home/u/a", 0, "s1"))
        .unwrap();
    store
        .record(&sample_entry(200, "cargo test", "/home/u/b", 101, "s2"))
        .unwrap();
    let global_scope = QueryScope {
        query: "",
        mode: FilterMode::Global,
        limit: 10,
        ..QueryScope::default()
    };
    assert_eq!(store.search(&global_scope).unwrap().len(), 2);
}

#[test]
fn store_records_filters_deduplicates_and_stats() {
    let store = Store::open_memory().unwrap();
    let e1 = sample_entry(100, "git status", "/home/u/a", 0, "s1");
    let e2 = sample_entry(200, "cargo test", "/home/u/b", 101, "s2");
    assert!(store.record(&e1).unwrap());
    assert!(!store.record(&e1).unwrap());
    assert!(store.record(&e2).unwrap());

    let dir_scope = QueryScope {
        query: "",
        mode: FilterMode::Directory,
        cwd: "/home/u/b",
        limit: 10,
        ..QueryScope::default()
    };
    let found = store.search(&dir_scope).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].command, "cargo test");

    let stats = store.stats(5).unwrap();
    assert_eq!(stats.total, 2);
    assert_eq!(stats.unique_commands, 2);
    assert_eq!(stats.succeeded, 1);
}

#[test]
fn parses_extended_and_plain_zsh_history() {
    let ext = import::parse_zsh_line(": 1700000000:12;cargo clippy", "u@utka").unwrap();
    assert_eq!(ext.timestamp, 1_700_000_000);
    assert_eq!(ext.duration_ms, 12_000);
    assert_eq!(ext.command, "cargo clippy");

    let plain = import::parse_zsh_line("ls -la", "u@utka").unwrap();
    assert_eq!(plain.command, "ls -la");
}

#[test]
fn lua_config_overrides_filter_and_colors() {
    let mut cfg = HistoryConfig::from_theme(&Theme::default());
    let script = r#"
        return function(theme)
            return {
                list_order = "top_down",
                filter_mode = "directory",
                max_results = 250,
                accent_fg = theme.ansi[3],
            }
        end
    "#;
    lua::apply_lua(&mut cfg, script, &Theme::default()).unwrap();
    assert_eq!(cfg.list_order, ListOrder::TopDown);
    assert_eq!(cfg.filter_mode, FilterMode::Directory);
    assert_eq!(cfg.max_results, 250);
}

#[test]
fn lua_can_disable_and_filter_recording() {
    let mut cfg = HistoryConfig::from_theme(&Theme::default());
    let script = r#"
        return {
            enabled = true,
            record_enabled = true,
            inspect_enabled = false,
            output_enabled = false,
            ignore_commands = { "SECRET", "export TOKEN" },
            title = "My History",
        }
    "#;
    lua::apply_lua(&mut cfg, script, &Theme::default()).unwrap();
    assert!(!cfg.inspect_enabled);
    assert!(!cfg.output_enabled);
    assert_eq!(cfg.title, "My History");
    assert!(cfg.allows_record("cargo test"));
    assert!(!cfg.allows_record("echo SECRET=123"));
    assert!(!cfg.allows_record("export TOKEN=abc"));

    cfg.record_enabled = false;
    assert!(!cfg.allows_record("cargo test"));
    cfg.record_enabled = true;
    cfg.enabled = false;
    assert!(!cfg.allows_record("cargo test"));
}

#[test]
fn search_modes_and_dedupe_work() {
    let store = Store::open_memory().unwrap();
    store
        .record(&sample_entry(
            100,
            "git push origin main",
            "/home/u",
            0,
            "s1",
        ))
        .unwrap();
    let mut dup = sample_entry(101, "git push origin main", "", 0, "zsh-import");
    dup.hostname = "utka:u".to_owned();
    store.record(&dup).unwrap();

    let prefix = QueryScope {
        query: "git p",
        mode: FilterMode::Global,
        search_mode: SearchMode::Prefix,
        limit: 10,
        ..QueryScope::default()
    };
    assert_eq!(store.search(&prefix).unwrap().len(), 2);

    let removed = store.dedupe_and_normalize().unwrap();
    assert_eq!(removed, 1);
    assert_eq!(store.count().unwrap(), 1);
}

#[test]
fn attach_output_updates_recent_entry() {
    let store = Store::open_memory().unwrap();
    store
        .record(&sample_entry(100, "ls -la", "/home/u", 0, "s1"))
        .unwrap();
    assert!(store.attach_output("ls -la", 102, "file1\nfile2").unwrap());
    let row = store
        .search(&QueryScope {
            mode: FilterMode::Global,
            limit: 1,
            ..QueryScope::default()
        })
        .unwrap();
    assert_eq!(row[0].output.as_deref(), Some("file1\nfile2"));
}

#[test]
fn format_and_shell_init_work() {
    assert_eq!(format::duration(16), "16ms");
    assert_eq!(format::duration(6_000), "6s");
    assert_eq!(format::relative_age(100, 220), "2m ago");
    assert!(init_script(ShellKind::Zsh, "/bin/dimaster").contains("bindkey '^R'"));
    assert!(init_script(ShellKind::Bash, "/bin/dimaster").contains("bind -x"));
    assert!(init_script(ShellKind::Fish, "/bin/dimaster").contains("fish_postexec"));
}

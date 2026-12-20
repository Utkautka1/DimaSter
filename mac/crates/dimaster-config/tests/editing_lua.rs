//! Сгенерированные настройки editing на обоих языках остаются корректным Lua.

use dimaster_config::{Config, parse, scaffold};

fn behavior(config: &Config) -> String {
    let files = scaffold(config);
    let file = files.iter().find(|f| f.path == "settings/behavior.lua");
    file.expect("behavior.lua").content.clone()
}

#[test]
fn generated_editing_table_loads_and_round_trips() {
    let config = Config::default();
    let loaded = parse(&behavior(&config), None).expect("Lua");
    assert_eq!(loaded.editing, config.editing);
}

#[test]
fn editing_is_fully_configurable() {
    let source = r#"return { editing = {
        editor = "nvim {file}", extensions = { "lua", "toml" }, extra_dirs = { "~/x" },
        skip = {}, depth = 2, binds_file = "my.lua", cancel_key = "f1", clear_key = "delete",
        reset_item = false, backup = false, backups_keep = 3, notice_ms = 10, reload_notice = false, reload_delay_ms = 7,
        ignore = { ".x" }, labels = { reloaded = "ok" },
    } }"#;
    let e = parse(source, None).expect("Lua").editing;
    assert_eq!(
        (e.editor.as_str(), e.depth, e.binds_file.as_str()),
        ("nvim {file}", 2, "my.lua")
    );
    assert_eq!(
        (e.reload_delay_ms, e.reload_notice, e.reset_item),
        (7, false, false)
    );
    assert_eq!(e.label("reloaded"), "ok");
    assert_eq!((e.backup, e.backups_keep, e.keep()), (false, 3, 0));
    let bad = r#"return { editing = { binds_file = "../x.lua" } }"#;
    assert!(parse(bad, None).is_err());
}

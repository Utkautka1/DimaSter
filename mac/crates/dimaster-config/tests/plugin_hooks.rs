//! Клавиши, таймеры, настройки и код завершения из плагинов.

use dimaster_config::{
    CellSnapshot, CursorInfo, Effect, GridSize, InputDecision, KeyDecision, KeyHookEvent, Plugins,
    RowSnapshot, Snapshot, ToolsLua, TopLua, TopProcessInfo, parse_with, run_fetch, user_styles,
};

const PLUGIN: &str = r##"
dimaster.bind("ctrl+shift+e", function() dimaster.send(dimaster.history()) end)
dimaster.bind("ctrl+j", function() return false end)
dimaster.every(0.01, function() dimaster.set({ window = { opacity = 0.5 }, theme = "nord" }) end)
dimaster.on("command", function(line, exit, seconds)
  dimaster.notify(line, tostring(exit) .. " " .. tostring(seconds))
end)
"##;

fn plugins(name: &str) -> Plugins {
    let directory =
        std::env::temp_dir().join(format!("dimaster-hooks-{}-{name}", std::process::id()));
    std::fs::create_dir_all(directory.join("plugins")).unwrap();
    std::fs::write(directory.join("plugins/p.lua"), PLUGIN).unwrap();
    let (plugins, errors) = Plugins::load(&directory).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    std::fs::remove_dir_all(directory).unwrap();
    plugins
}

#[test]
fn keys_can_consume_or_pass() {
    let plugins = plugins("keys");
    assert_eq!(plugins.keys().len(), 2);
    let snapshot = Snapshot {
        history: "old line".into(),
        ..Snapshot::default()
    };
    let (consumed, effects) = plugins.key(0, snapshot);
    assert!(consumed);
    assert_eq!(effects, [Effect::Send("old line".into())]);
    assert!(!plugins.key(1, Snapshot::default()).0);
}

#[test]
fn timers_set_settings_and_commands_report_exit() {
    let plugins = plugins("timers");
    assert_eq!(plugins.timers(), [1.0]);
    let [Effect::Set(literal)] = &plugins.tick(0, Snapshot::default())[..] else {
        panic!("нет настроек");
    };
    let source = "return { window = { blur = false } }";
    let config = parse_with(source, None, std::slice::from_ref(literal)).unwrap();
    assert_eq!((config.window.opacity, config.window.blur), (0.5, false));
    let effects = plugins.command_finished("make", 2, 1.5, Snapshot::default());
    let expected = Effect::Notify {
        title: "make".into(),
        body: "2 1.5".into(),
    };
    assert_eq!(effects, [expected]);
}

const EXT_PLUGIN: &str = r##"
dimaster.on_key(function(ev) if ev.key == "f12" then return { send = "OK" } end end)
dimaster.on_input(function(txt, src) if src == "paste" then return txt:upper() end end)
dimaster.on_cells(function() return { { row = 1, col = 2, len = 3, fg = "#ff0000", bold = true } } end)
dimaster.command("ask", "ask", function()
  local c = dimaster.cell(1, 1)
  dimaster.pick({ title = "T", items = { { label = "One", value = "v1" } } }, function(v)
    dimaster.send(c.ch .. ":" .. v)
  end)
end)
"##;

const EXT_BAR: &str = r##"
dimaster.statusbar(function()
  return { left = { { text = "btn", on_click = function() dimaster.notice("hi") end } } }
end)
"##;

fn test_snapshot() -> Snapshot {
    let cell = CellSnapshot {
        ch: "h".into(),
        ..Default::default()
    };
    let row = RowSnapshot {
        text: "hello".into(),
        wrapped: false,
        cells: vec![cell],
    };
    Snapshot {
        size: GridSize {
            rows: 1,
            cols: 5,
            ..Default::default()
        },
        cursor: CursorInfo {
            row: 0,
            col: 0,
            visible: true,
            shape: "bar".into(),
        },
        rows: vec![row],
        ..Default::default()
    }
}

fn load_ext(tag: &str) -> (Plugins, Snapshot, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("dimaster-ext-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("plugins")).unwrap();
    std::fs::write(dir.join("plugins/ext.lua"), EXT_PLUGIN).unwrap();
    std::fs::write(dir.join("statusbar.lua"), EXT_BAR).unwrap();
    let (plugins, errors) = Plugins::load(&dir).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    (plugins, test_snapshot(), dir)
}

#[test]
fn hot_hooks_work() {
    let (plugins, snap, dir) = load_ext("hot");
    let ev = KeyHookEvent {
        key: "f12".into(),
        ..Default::default()
    };
    assert_eq!(
        plugins.key_event(&ev, snap.clone()).0,
        KeyDecision::Send("OK".into())
    );
    assert_eq!(
        plugins.input_text("abc", "paste", snap.clone()).0,
        InputDecision::Replace("ABC".into())
    );
    assert_eq!(plugins.cell_patches(&[0], snap).len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dialogs_and_clicks_work() {
    let (plugins, snap, dir) = load_ext("dlg");
    let effects = plugins.run("ask", snap.clone());
    let Effect::Pick { id, .. } = &effects[0] else {
        panic!("expected Pick")
    };
    assert_eq!(
        plugins.resolve_callback(*id, Some("v1"), Some("One"), snap.clone()),
        [Effect::Send("h:v1".into())]
    );
    let bar = plugins.status(&[], snap).unwrap();
    let tok = bar.rows[0].left[0].click.as_deref().unwrap();
    let cb_id: u64 = tok.strip_prefix("__cb:").unwrap().parse().unwrap();
    assert_eq!(
        plugins.resolve_callback(cb_id, None, None, Snapshot::default()),
        [Effect::Notice("hi".into())]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn user_styles_and_fetch_work() {
    let dir = std::env::temp_dir().join(format!("dimaster-all-lua-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("styles")).unwrap();
    let src =
        "return { title = 'Мой', scene = 'grid', shade = 30, settings = { padding = { 10, 10 } } }";
    std::fs::write(dir.join("styles/own.lua"), src).unwrap();
    let styles = user_styles(&dir);
    assert_eq!((styles.len(), styles[0].title.as_str()), (1, "Мой"));
    let fetch = run_fetch(
        "return { lines = { color('#112233', bar(50, 4)) } }",
        None,
        &[],
    )
    .unwrap();
    assert!(fetch.lines[0].contains("\x1b[38;2;17;34;51m[##--]"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn top_and_tools_lua_work() {
    let top = TopLua::from_source(
        "return { filter = function(p) return p.pid > 1 end, format = function(p, c, v) return v .. '!' end }",
        None,
    ).unwrap();
    let proc = TopProcessInfo {
        pid: 2,
        parent: 1,
        user: "u",
        nice: 0,
        threads: 1,
        memory: 1024,
        cpu: 1.0,
        mem: 0.5,
        state: 'R',
        command: "sh",
    };
    assert!(top.filter(&proc));
    assert_eq!(top.format(&proc, "pid", "2").as_deref(), Some("2!"));
    let tools =
        ToolsLua::from_source("return { trash_allow = function() return 'no' end }", None).unwrap();
    assert_eq!(tools.trash_allow("x").unwrap_err(), "no");
}

//! Загрузка плагинов, события, команды и защита от зависаний.

use dimaster_config::{Effect, Plugins, Snapshot, SpawnResult};

fn load(files: &[(&str, &str)]) -> (Plugins, Vec<String>, std::path::PathBuf) {
    let unique = format!("dimaster-plugins-{}-{}", std::process::id(), files[0].0);
    let directory = std::env::temp_dir().join(unique);
    std::fs::create_dir_all(directory.join("plugins")).unwrap();
    for (name, source) in files {
        std::fs::write(directory.join("plugins").join(name), source).unwrap();
    }
    let (plugins, errors) = Plugins::load(&directory).unwrap();
    (plugins, errors, directory)
}

#[test]
fn commands_events_and_snapshot() {
    let (plugins, errors, directory) = load(&[(
        "a.lua",
        "dimaster.command('hi', 'Привет', function() dimaster.send(dimaster.cwd()) end)
         dimaster.on('title', function(t) dimaster.notify('t', t) end)",
    )]);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(plugins.commands(), [("hi".to_owned(), "Привет".to_owned())]);
    let snapshot = Snapshot {
        cwd: "/tmp".into(),
        ..Snapshot::default()
    };
    assert_eq!(plugins.run("hi", snapshot), [Effect::Send("/tmp".into())]);
    let notify = Effect::Notify {
        title: "t".into(),
        body: "x".into(),
    };
    assert_eq!(plugins.emit("title", "x", Snapshot::default()), [notify]);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn broken_and_endless_plugins_do_not_block_others() {
    let (plugins, errors, directory) = load(&[
        ("b.lua", "this is not lua"),
        ("c.lua", "while true do end"),
        (
            "d.lua",
            "dimaster.on('startup', function() error('x') end)
             dimaster.on('startup', function() while true do end end)
             dimaster.command('ok', 'ok', function() dimaster.action('copy') end)",
        ),
    ]);
    assert_eq!(errors.len(), 2);
    assert!(plugins.emit("startup", "", Snapshot::default()).is_empty());
    assert_eq!(
        plugins.run("ok", Snapshot::default()),
        [Effect::Action("copy".into())]
    );
    std::fs::remove_dir_all(directory).unwrap();
}

fn ok_spawn() -> SpawnResult {
    SpawnResult {
        ok: true,
        code: 0,
        stdout: "ok".into(),
        stderr: String::new(),
        timed_out: false,
    }
}

#[test]
fn spawn_and_cancel_effects() {
    let script = "dimaster.command('run_bg', 'bg', function()
      local id = dimaster.spawn('printf', {'ok'}, function(r) dimaster.notice(r.stdout) end)
      dimaster.cancel_spawn(id)
    end)";
    let (plugins, errors, directory) = load(&[("spawn.lua", script)]);
    assert!(errors.is_empty(), "{errors:?}");
    let effects = plugins.run("run_bg", Snapshot::default());
    let Effect::Spawn(req) = &effects[0] else {
        panic!("{effects:?}")
    };
    assert!(matches!(effects[1], Effect::CancelSpawn(id) if id == req.id));
    let out = plugins.resolve_spawn(req.id, &ok_spawn(), Snapshot::default());
    assert_eq!(out, [Effect::Notice("ok".into())]);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn eval_runs_code_and_effects() {
    let (plugins, errors, directory) =
        load(&[("ev.lua", "dimaster.command('c', 't', function() end)")]);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(plugins.has_command("c"));
    let (out, fx) = plugins
        .eval("dimaster.copy('x'); return 2 + 2", Snapshot::default())
        .unwrap();
    assert_eq!(out.as_deref(), Some("4"));
    assert_eq!(fx, [Effect::Copy("x".into())]);
    std::fs::remove_dir_all(directory).unwrap();
}

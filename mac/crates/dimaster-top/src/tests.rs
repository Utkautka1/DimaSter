use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use dimaster_config::Monitor;

use crate::app::{App, Mode};
use crate::details;
use crate::process::{Process, parse_stat, users};
use crate::rows::{Filter, rows};
use crate::{render, system};

fn process(pid: i32, parent: i32, cpu: f64, command: &str) -> Process {
    Process {
        pid,
        parent,
        cpu,
        command: command.into(),
        ..Process::default()
    }
}

#[test]
fn parses_proc_files() {
    let stat = "7 (a) b) S 1 7 7 0 -1 0 0 0 0 0 30 12 0 0 20 -5 3 0 99 1000 2 0";
    let p = parse_stat(stat, 4096).expect("stat");
    assert_eq!(
        (p.pid, p.parent, p.ticks, p.nice, p.threads),
        (7, 1, 42, -5, 3)
    );
    assert_eq!((p.command.as_str(), p.memory), ("a) b", 8192));
    assert_eq!(users("root:x:0:0::/:/bin/sh")[&0], "root");
    assert_eq!(system::cpu_ticks("cpu 1 1 1 6 1\nintr 5"), [(3, 10)]);
    let dev = "h\n lo: 9 0 0 0 0 0 0 0 9\n eth0: 5 0 0 0 0 0 0 0 7";
    assert_eq!(system::network(dev), (5, 7));
}

#[test]
fn sorts_filters_and_builds_a_tree() {
    let all = [
        process(1, 0, 1.0, "init"),
        process(2, 1, 5.0, "zsh"),
        process(3, 1, 9.0, "vim"),
        process(4, 2, 0.0, "zsh -c"),
    ];
    let mut filter = Filter {
        text: "",
        user: None,
        sort: "cpu",
        reverse: false,
        tree: false,
    };
    let pids = |f: &Filter| {
        rows(&all, f)
            .iter()
            .map(|r| (all[r.0].pid, r.1))
            .collect::<Vec<_>>()
    };
    assert_eq!(pids(&filter), [(3, 0), (2, 0), (1, 0), (4, 0)]);
    filter.tree = true;
    assert_eq!(pids(&filter), [(1, 0), (3, 1), (2, 1), (4, 2)]);
    filter.text = "zsh";
    assert_eq!(pids(&filter), [(2, 0), (4, 1)]);
}

#[test]
fn draws_a_full_frame_and_asks_before_a_signal() {
    let mut app = App::new(Monitor::default());
    let press =
        |app: &mut App, c| app.press(KeyEvent::new(KeyCode::Char(c), KeyModifiers::empty()));
    for (width, height) in [(120, 40), (20, 6)] {
        assert_eq!(render::frame(&mut app, width, height).len(), height);
    }
    press(&mut app, 'x');
    assert!(matches!(app.mode, Mode::Confirm(..)));
    press(&mut app, 'n');
    assert_eq!(app.mode, Mode::Table);
    press(&mut app, 'm');
    assert_eq!(app.tagged.len(), 1);
    press(&mut app, 'U');
    assert!(app.tagged.is_empty());
    press(&mut app, 'K');
    assert_eq!(app.mode, Mode::Signals(0));
    assert!(render::frame(&mut app, 80, 20)[0].contains("SIGTERM"));
    press(&mut app, 'n');
    app.press(KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()));
    assert!(matches!(app.mode, Mode::Details(..)));
    press(&mut app, 'n');
    press(&mut app, 'q');
    assert!(app.done);
}

#[test]
fn reads_only_listening_ports_of_the_process() {
    let sockets = ["77"].into_iter().collect();
    let line = "0: 0100007F:1F90 00000000:0000 0A 0:0 0:0 0 1000 0 77 1";
    assert_eq!(details::listening(line, &sockets, false), Some(8080));
    let connected = line.replace(" 0A ", " 01 ");
    assert_eq!(details::listening(&connected, &sockets, false), None);
}

#[test]
fn arrows_and_letters_move_both_ways() {
    let mut app = App::new(Monitor::default());
    let press = |app: &mut App, code| app.press(KeyEvent::new(code, KeyModifiers::empty()));
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('j'));
    assert_eq!(app.selected, 2);
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Char('k'));
    assert_eq!(app.selected, 0);
}

#[test]
fn monitor_lua_defaults_and_overrides_work() {
    let mut config = Monitor {
        reverse: true,
        own_only: true,
        interval_steps: vec![400, 900],
        interval_ms: 400,
        ..Monitor::default()
    };
    if let Some(entry) = config.sizes.iter_mut().find(|s| s.0 == "page_step") {
        entry.1 = 2;
    }
    if let Some(entry) = config.labels.iter_mut().find(|l| l.0 == "hint") {
        entry.1 = "custom-hint".to_owned();
    }
    let mut app = App::new(config);
    assert!(app.flags.reverse);
    assert!(app.flags.own_only);
    let frame = render::frame(&mut app, 80, 20);
    assert!(frame.last().is_some_and(|s| s.contains("custom-hint")));
    app.press(KeyEvent::new(KeyCode::PageDown, KeyModifiers::empty()));
    assert_eq!(app.selected, 2.min(app.rows.len().saturating_sub(1)));
}

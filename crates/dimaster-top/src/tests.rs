use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use dimaster_config::Monitor;

use crate::app::{App, Mode};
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
    press(&mut app, 'q');
    assert!(app.done);
}

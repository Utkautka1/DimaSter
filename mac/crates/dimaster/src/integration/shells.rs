//! Запуск настоящих bash, zsh и fish с нашей интеграцией в PTY.
//!
//! Юнит-тест `plan` проверяет только список аргументов. Здесь shell
//! действительно стартует с этими аргументами, выполняет команды, и в потоке
//! ищутся метки `OSC 133` (начало приглашения, запуск, код выхода): без них не
//! работают полосы ошибок, переходы по командам и защита ввода. Отсутствующий
//! в системе shell пропускается.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use dimaster_grid::{Size, Terminal};
use dimaster_pty::{Pty, WindowSize};

use super::{install, plan};

// shell, который не ответил за это время, считается зависшим
const TIMEOUT: Duration = Duration::from_secs(20);
const SIZE: WindowSize = WindowSize {
    rows: 24,
    cols: 100,
};

fn installed(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(program))
        .find(|p| p.is_file())
}

// изолированный дом: ни ~/.bashrc, ни ~/.zshrc, ни конфиг fish пользователя не читаются
fn sandbox(shell: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dimaster-shell-{}-{shell}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("home")).unwrap();
    dir
}

fn command(program: &Path, shell: &str, dir: &Path) -> Command {
    let scripts = dir.join("scripts");
    install(&scripts).unwrap();
    let injection = plan(shell, &scripts, None);
    let mut cmd = Command::new(program);
    cmd.args(&injection.args);
    cmd.env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", dir.join("home/.config"))
        .env("XDG_DATA_HOME", dir.join("home/.local/share"))
        .env("TERM", "xterm-256color")
        // переменные плана после env_clear, иначе они были бы стёрты
        .envs(injection.env);
    cmd
}

fn spawn(shell: &str, dir: &Path) -> Option<Pty> {
    let program = installed(shell)?;
    Some(Pty::spawn(command(&program, shell, dir), SIZE).unwrap())
}

/// Выполняет команды и возвращает весь вывод до выхода shell.
fn session(shell: &str, lines: &[&str]) -> Option<Vec<u8>> {
    let dir = sandbox(shell);
    let mut pty = spawn(shell, &dir)?;
    let mut script = lines.join("\n");
    script.push_str("\nexit\n");
    pty.write_all(script.as_bytes()).unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = pty.read_to_end(&mut out);
        let _ = tx.send(out);
    });
    let out = rx.recv_timeout(TIMEOUT).expect("shell завис");
    let _ = std::fs::remove_dir_all(dir);
    Some(out)
}

fn has(out: &[u8], needle: &str) -> bool {
    out.windows(needle.len()).any(|w| w == needle.as_bytes())
}

fn bash_supports_ps0() -> bool {
    let Ok(out) = std::process::Command::new("bash")
        .args([
            "-c",
            "printf '%s' \"${BASH_VERSINFO[0]}.${BASH_VERSINFO[1]}\"",
        ])
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let Some((maj, min)) = text.trim().split_once('.') else {
        return false;
    };
    let (Ok(maj), Ok(min)) = (maj.parse::<u32>(), min.parse::<u32>()) else {
        return false;
    };
    (maj, min) >= (4, 4)
}

fn check_marks(shell: &str) {
    let Some(out) = session(shell, &["true", "false", "echo dimaster-ok"]) else {
        eprintln!("{shell} не установлен, проверка пропущена");
        return;
    };
    let text = String::from_utf8_lossy(&out);
    let full = shell != "bash" || bash_supports_ps0();
    let marks: &[&str] = if full {
        &[
            "\x1b]133;A\x07",
            "\x1b]133;C\x07",
            "\x1b]133;D;0\x07",
            "\x1b]133;D;1\x07",
        ]
    } else {
        // Встроенный bash 3.2 в macOS не поддерживает PS0 для метки 133;C.
        &["\x1b]133;A\x07", "\x1b]133;D;0\x07", "\x1b]133;D;1\x07"]
    };
    for mark in marks {
        assert!(has(&out, mark), "{shell}: нет метки {mark:?} в {text:?}");
    }
    if full {
        assert!(
            has(&out, "\x1b]633;E;false\x07"),
            "{shell}: нет текста команды"
        );
    }
}

#[test]
fn bash_emits_command_marks() {
    check_marks("bash");
}

#[test]
fn zsh_emits_command_marks() {
    check_marks("zsh");
}

#[test]
fn fish_emits_command_marks() {
    check_marks("fish");
}

#[test]
fn marks_do_not_leak_onto_the_screen() {
    let Some(out) = session("bash", &["echo dimaster-ok"]) else {
        return;
    };
    let mut term = Terminal::new(Size {
        rows: 24,
        cols: 100,
    });
    term.advance(&out);
    let screen = term.text();
    assert!(screen.contains("dimaster-ok"), "{screen}");
    assert!(!screen.contains("133;"), "{screen}");
}

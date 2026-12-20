//! Данные для виджетов. Собираются в отдельном потоке: git и docker бывают
//! медленными и не должны задерживать окно.
//!
//! Команды запускаются в чужих каталогах, поэтому у git отключены fsmonitor и
//! хуки из конфига репозитория, а версии инструментов спрашиваются из `/`.

use dimaster_i18n::tr;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use dimaster_docker::capture;

use crate::assist::system;

// тактов в секунде в /proc/<pid>/stat на всех распространённых ядрах
const TICKS: f64 = 100.0;
pub(crate) type Facts = Vec<(String, String)>;

/// Что нужно знать потоку сбора; обновляется окном.
#[derive(Debug, Default, Clone)]
pub(crate) struct Target {
    pub(crate) cwd: Option<PathBuf>,
    // номер процесса shell; 0 — ещё не запущен
    pub(crate) shell: u32,
    pub(crate) docker: bool,
    /// Разрешено ли запускать `git status`.
    pub(crate) git_changes: bool,
}

#[derive(Debug, PartialEq)]
struct Process {
    name: String,
    group: i32,
    foreground: i32,
    ticks: u64,
    // страницы по 4 КиБ
    pages: u64,
}

// имя в скобках может содержать пробелы, поэтому режем по последней скобке
#[cfg(any(target_os = "linux", test))]
fn parse_stat(stat: &str) -> Option<Process> {
    let (head, tail) = stat.rsplit_once(')')?;
    let name = head.split_once('(')?.1.to_owned();
    let fields: Vec<&str> = tail.split_whitespace().collect();
    let number = |i: usize| fields.get(i)?.parse::<i64>().ok();
    Some(Process {
        name,
        group: number(2)? as i32,
        foreground: number(5)? as i32,
        ticks: (number(11)? + number(12)?) as u64,
        pages: number(21)? as u64,
    })
}

#[cfg(target_os = "linux")]
fn process(pid: &str) -> Option<Process> {
    parse_stat(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

#[cfg(any(target_os = "macos", test))]
fn ns_to_ticks(ns: u64) -> u64 {
    ns / 10_000_000
}

#[cfg(any(target_os = "macos", test))]
fn bytes_to_pages_4k(bytes: u64) -> u64 {
    bytes / 4096
}

#[cfg(any(target_os = "macos", test))]
fn c_bytes_name(raw: &[u8]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end])
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(target_os = "macos")]
mod macos_proc {
    use std::mem::{size_of, zeroed};

    use super::{Process, bytes_to_pages_4k, c_bytes_name, ns_to_ticks};

    const PROC_PIDTASKALLINFO: libc::c_int = 2;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ProcBsdInfo {
        pbi_flags: u32,
        pbi_status: u32,
        pbi_xstatus: u32,
        pbi_pid: u32,
        pbi_ppid: u32,
        pbi_uid: libc::uid_t,
        pbi_gid: libc::gid_t,
        pbi_ruid: libc::uid_t,
        pbi_rgid: libc::gid_t,
        pbi_svuid: libc::uid_t,
        pbi_svgid: libc::gid_t,
        rfu_1: u32,
        pbi_comm: [libc::c_char; 16],
        pbi_name: [libc::c_char; 32],
        pbi_nfiles: u32,
        pbi_pgid: u32,
        pbi_pjobc: u32,
        e_tdev: u32,
        e_tpgid: u32,
        pbi_nice: i32,
        pbi_start_tvsec: u64,
        pbi_start_tvusec: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ProcTaskInfo {
        pti_virtual_size: u64,
        pti_resident_size: u64,
        pti_total_user: u64,
        pti_total_system: u64,
        _rest: [u8; 64],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ProcTaskAllInfo {
        pbsd: ProcBsdInfo,
        ptinfo: ProcTaskInfo,
    }

    unsafe extern "C" {
        fn proc_listallpids(buffer: *mut libc::c_void, buffersize: libc::c_int) -> libc::c_int;
        fn proc_pidinfo(
            pid: libc::c_int,
            flavor: libc::c_int,
            arg: u64,
            buffer: *mut libc::c_void,
            buffersize: libc::c_int,
        ) -> libc::c_int;
    }

    fn fetch_task_all_info(pid: i32) -> Option<ProcTaskAllInfo> {
        // SAFETY: нулевой буфер допустим для PROC_PIDTASKALLINFO.
        let mut info: ProcTaskAllInfo = unsafe { zeroed() };
        let expected = size_of::<ProcTaskAllInfo>() as libc::c_int;
        // SAFETY: указатель info действителен на expected байт.
        let got = unsafe {
            proc_pidinfo(
                pid,
                PROC_PIDTASKALLINFO,
                0,
                (&mut info as *mut ProcTaskAllInfo).cast(),
                expected,
            )
        };
        (got == expected).then_some(info)
    }

    pub(super) fn read(pid: i32) -> Option<Process> {
        let info = fetch_task_all_info(pid)?;
        let raw_name: Vec<u8> = info.pbsd.pbi_name.iter().map(|&c| c as u8).collect();
        let cpu_ns = info
            .ptinfo
            .pti_total_user
            .saturating_add(info.ptinfo.pti_total_system);
        Some(Process {
            name: c_bytes_name(&raw_name),
            group: info.pbsd.pbi_pgid as i32,
            foreground: info.pbsd.e_tpgid as i32,
            ticks: ns_to_ticks(cpu_ns),
            pages: bytes_to_pages_4k(info.ptinfo.pti_resident_size),
        })
    }

    pub(super) fn all() -> Vec<Process> {
        // SAFETY: NULL запрашивает количество PID.
        let count = unsafe { proc_listallpids(std::ptr::null_mut(), 0) };
        if count <= 0 {
            return Vec::new();
        }
        let mut pids = vec![0i32; (count as usize).saturating_add(32)];
        let bytes = (pids.len().saturating_mul(size_of::<i32>())) as libc::c_int;
        // SAFETY: pids выделен ровно на bytes байт.
        let filled = unsafe { proc_listallpids(pids.as_mut_ptr().cast(), bytes) };
        if filled <= 0 {
            return Vec::new();
        }
        pids.truncate(filled as usize);
        pids.into_iter()
            .filter(|&pid| pid > 0)
            .filter_map(read)
            .collect()
    }
}

/// Имена самой оболочки и всех программ, занимающих сейчас терминал.
#[cfg(target_os = "linux")]
pub(crate) fn running_programs(shell: u32) -> Vec<String> {
    let Some(own) = process(&shell.to_string()) else {
        return Vec::new();
    };
    let group = own.foreground;
    let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    let members = entries
        .filter_map(|e| process(e.file_name().to_str()?))
        .filter(|p| p.group == group);
    std::iter::once(own.name)
        .chain(members.map(|p| p.name))
        .collect()
}

/// Имена самой оболочки и всех программ, занимающих сейчас терминал.
#[cfg(target_os = "macos")]
pub(crate) fn running_programs(shell: u32) -> Vec<String> {
    let Some(own) = macos_proc::read(shell as i32) else {
        return Vec::new();
    };
    let group = own.foreground;
    let members = macos_proc::all().into_iter().filter(|p| p.group == group);
    std::iter::once(own.name)
        .chain(members.map(|p| p.name))
        .collect()
}

// процессы группы, занимающей терминал
#[cfg(target_os = "linux")]
fn foreground(shell: u32) -> Option<(String, u64, u64)> {
    let own = process(&shell.to_string())?;
    if own.foreground == own.group || own.foreground <= 0 {
        return None;
    }
    let entries = std::fs::read_dir("/proc").ok()?.flatten();
    let members = entries
        .filter_map(|e| process(e.file_name().to_str()?))
        .filter(|p| p.group == own.foreground);
    let mut total: Option<(String, u64, u64)> = None;
    for member in members {
        let sum = total.get_or_insert((member.name, 0, 0));
        sum.1 += member.ticks;
        sum.2 += member.pages;
    }
    total
}

#[cfg(target_os = "macos")]
fn foreground(shell: u32) -> Option<(String, u64, u64)> {
    let own = macos_proc::read(shell as i32)?;
    if own.foreground == own.group || own.foreground <= 0 {
        return None;
    }
    let mut total: Option<(String, u64, u64)> = None;
    for member in macos_proc::all()
        .into_iter()
        .filter(|p| p.group == own.foreground)
    {
        let sum = total.get_or_insert((member.name, 0, 0));
        sum.1 = sum.1.saturating_add(member.ticks);
        sum.2 = sum.2.saturating_add(member.pages);
    }
    total
}

fn output(program: &str, args: &[&str], directory: &Path) -> Option<String> {
    let mut command = Command::new(program);
    command.args(args).current_dir(directory);
    capture(command, dimaster_limits::SENSOR_TIMEOUT.secs()).ok()
}

// каталог .git этого репозитория; в worktree вместо него файл со ссылкой
fn git_directory(directory: &Path) -> Option<PathBuf> {
    let found = directory
        .ancestors()
        .map(|d| d.join(".git"))
        .find(|p| p.exists())?;
    if found.is_dir() {
        return Some(found);
    }
    let pointer = std::fs::read_to_string(&found).ok()?;
    let target = pointer.strip_prefix("gitdir:")?.trim();
    Some(found.parent()?.join(target))
}

// «ref: refs/heads/main» или хэш отсоединённого HEAD
fn parse_head(head: &str) -> Option<String> {
    let head = head.trim();
    let name = match head.strip_prefix("ref: refs/heads/") {
        Some(branch) => branch,
        None => head.get(..7)?,
    };
    Some(name.chars().filter(|c| !c.is_control()).take(80).collect())
}

/// Ветка читается из файла: сам git при этом не запускается.
fn branch(directory: &Path) -> Option<String> {
    parse_head(&std::fs::read_to_string(git_directory(directory)?.join("HEAD")).ok()?)
}

fn changes(directory: &Path) -> Option<usize> {
    const SAFE: [&str; 5] = [
        "--no-optional-locks",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
    ];
    let args = [&SAFE[..], &["status", "--porcelain=v1"]].concat();
    Some(output("git", &args, directory)?.lines().count())
}

// проект на этом языке — если в каталоге есть его файл
const TOOLS: [(&str, &[&str], &str, &str); 3] = [
    ("node", &["package.json"], "node", "--version"),
    (
        "python",
        &["pyproject.toml", "requirements.txt", "setup.py"],
        "python3",
        "--version",
    ),
    ("go", &["go.mod"], "go", "version"),
];

// «v22.1.0», «Python 3.13.1», «go version go1.24 linux/amd64»
fn version_number(text: &str) -> Option<String> {
    let word = text.split_whitespace().find(|w| w.contains('.'))?;
    Some(
        word.trim_start_matches(|c: char| !c.is_ascii_digit())
            .to_owned(),
    )
}

/// Состояние между опросами: загрузка CPU считается по разнице.
#[derive(Debug, Default)]
struct Sampler {
    versions: HashMap<(&'static str, PathBuf), Option<String>>,
    previous: Option<(String, u64, Instant)>,
    // прошлый замер всей машины
    ticks: Option<system::Ticks>,
}

impl Sampler {
    fn usage(&mut self, shell: u32, facts: &mut Facts) {
        let Some((name, ticks, pages)) = foreground(shell) else {
            self.previous = None;
            return;
        };
        let now = Instant::now();
        let cpu = self
            .previous
            .take()
            .filter(|p| p.0 == name)
            .map_or(0.0, |(_, before, at)| {
                let busy = ticks.saturating_sub(before) as f64 / TICKS;
                busy / now.duration_since(at).as_secs_f64().max(0.1) * 100.0
            });
        facts.push(("process".into(), name.clone()));
        facts.push(("cpu".into(), format!("{cpu:.0}")));
        facts.push((
            "memory".into(),
            format!("{} {}", pages * 4 / 1024, tr("МБ")),
        ));
        self.previous = Some((name, ticks, now));
    }

    fn repository(directory: &Path, count: bool, facts: &mut Facts) {
        let Some(branch) = branch(directory) else {
            return;
        };
        facts.push(("git_branch".into(), branch));
        let changed = count
            .then(|| changes(directory))
            .flatten()
            .filter(|&n| n > 0);
        facts.extend(changed.map(|n| ("git_changes".into(), n.to_string())));
    }

    fn project(&mut self, directory: &Path, facts: &mut Facts) {
        if self.versions.len() > 64 {
            self.versions.clear();
        }
        for (name, markers, program, flag) in TOOLS {
            if !markers.iter().any(|m| directory.join(m).exists()) {
                continue;
            }
            let key = (name, directory.to_path_buf());
            let version = self
                .versions
                .entry(key)
                .or_insert_with(|| version_number(&output(program, &[flag], directory)?));
            facts.extend(version.clone().map(|v| (name.into(), v)));
        }
    }

    fn sample(&mut self, target: &Target) -> Facts {
        let mut facts = Facts::new();
        if let Some(directory) = &target.cwd {
            facts.push(("cwd".into(), directory.display().to_string()));
            Self::repository(directory, target.git_changes, &mut facts);
            self.project(directory, &mut facts);
        }
        if target.shell != 0 {
            self.usage(target.shell, &mut facts);
            system::sample(&mut self.ticks, &mut facts);
        }
        if target.docker {
            docker(&mut facts);
        }
        facts
    }
}

fn docker(facts: &mut Facts) {
    let args = ["ps", "-a", "--format", "{{.State}}"];
    let Some(text) = output("docker", &args, Path::new("/")) else {
        return;
    };
    let running = text.lines().filter(|l| *l == "running").count();
    facts.push(("docker_running".into(), running.to_string()));
    facts.push((
        "docker_stopped".into(),
        (text.lines().count() - running).to_string(),
    ));
}

/// Запускает опрос; поток завершается, когда `deliver` возвращает `false`.
pub(crate) fn start(
    interval: Duration,
    target: Arc<Mutex<Target>>,
    deliver: impl Fn(Facts) -> bool + Send + 'static,
) {
    thread::spawn(move || {
        let mut sampler = Sampler::default();
        loop {
            let current = target.lock().map(|t| t.clone()).unwrap_or_default();
            if !deliver(sampler.sample(&current)) {
                return;
            }
            thread::sleep(interval);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stat_head_and_versions() {
        let stat = "7 (a b) S 1 7 7 34816 9 0 0 0 0 0 3 4 0 0 20 0 1 0 5 1000 256 0";
        let parsed = parse_stat(stat).unwrap();
        assert_eq!(
            (parsed.name.as_str(), parsed.group, parsed.foreground),
            ("a b", 7, 9)
        );
        assert_eq!((parsed.ticks, parsed.pages), (7, 256));
        assert_eq!(parse_head("ref: refs/heads/feat/x\n").unwrap(), "feat/x");
        assert_eq!(parse_head("0123456789abcdef\n").unwrap(), "0123456");
        assert_eq!(
            version_number("go version go1.24.1 linux/amd64").unwrap(),
            "1.24.1"
        );
        assert_eq!(version_number("v22.1.0\n").unwrap(), "22.1.0");
    }

    // фильтр репозитория не должен запускаться, пока подсчёт выключен
    #[test]
    fn branch_is_read_without_running_git() {
        let root = std::env::temp_dir().join(format!("dimaster-git-{}", std::process::id()));
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::create_dir_all(root.join("sub")).unwrap();
        assert_eq!(branch(&root.join("sub")).unwrap(), "main");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn converts_macos_process_units() {
        assert_eq!(ns_to_ticks(150_000_000), 15);
        assert_eq!(bytes_to_pages_4k(16_384), 4);
        assert_eq!(c_bytes_name(b"zsh\x07\0ignored"), "zsh");
    }
}

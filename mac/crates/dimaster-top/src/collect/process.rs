//! Список процессов из `/proc/<pid>`.

use std::collections::HashMap;
#[cfg(target_os = "linux")]
use std::fs::{read, read_dir, read_to_string};
#[cfg(target_os = "linux")]
use std::os::unix::fs::MetadataExt;

#[derive(Debug, Clone, Default)]
pub(crate) struct Process {
    pub(crate) pid: i32,
    pub(crate) parent: i32,
    pub(crate) user: u32,
    pub(crate) state: char,
    pub(crate) nice: i64,
    pub(crate) threads: u64,
    // резидентная память в байтах
    pub(crate) memory: u64,
    // тики процессора за всю жизнь процесса
    pub(crate) ticks: u64,
    // момент запуска: отличает процесс от нового с тем же номером
    pub(crate) started: u64,
    pub(crate) cpu: f64,
    pub(crate) command: String,
}

// чужая командная строка может содержать управляющие последовательности
#[cfg(any(target_os = "linux", test))]
fn printable(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw).replace('\0', " ");
    let safe: String = text.chars().filter(|c| !c.is_control()).collect();
    safe.trim().to_owned()
}

/// Разбор `stat`; имя в скобках может содержать пробелы и скобки.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_stat(stat: &str, page: u64) -> Option<Process> {
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    let fields: Vec<&str> = stat.get(close + 1..)?.split_whitespace().collect();
    let number = |i: usize| fields.get(i).and_then(|f| f.parse::<i64>().ok());
    let unsigned = |i: usize| number(i).map(|v| v.max(0) as u64);
    Some(Process {
        pid: stat[..open].trim().parse().ok()?,
        command: printable(stat.get(open + 1..close)?.as_bytes()),
        state: fields.first()?.chars().next()?,
        parent: number(1)? as i32,
        ticks: unsigned(11)? + unsigned(12)?,
        nice: number(16)?,
        threads: unsigned(17)?,
        started: unsigned(19)?,
        memory: unsigned(21)? * page,
        ..Process::default()
    })
}

#[cfg(target_os = "linux")]
pub(crate) fn one(pid: i32, page: u64) -> Option<Process> {
    let directory = format!("/proc/{pid}");
    let stat = read_to_string(format!("{directory}/stat")).ok()?;
    let mut process = parse_stat(&stat, page)?;
    process.user = std::fs::metadata(&directory).ok()?.uid();
    let line = printable(&read(format!("{directory}/cmdline")).unwrap_or_default());
    // у потоков ядра командной строки нет — остаётся имя
    if !line.is_empty() {
        process.command = line;
    }
    Some(process)
}

#[cfg(target_os = "macos")]
pub(crate) fn one(pid: i32, _page: u64) -> Option<Process> {
    super::macos_ffi::one_process(pid)
}

#[cfg(target_os = "linux")]
pub(crate) fn all(page: u64) -> Vec<Process> {
    let Ok(entries) = read_dir("/proc") else {
        return Vec::new();
    };
    let ids = entries.flatten();
    let ids = ids.filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok());
    ids.filter_map(|pid| one(pid, page)).collect()
}

#[cfg(target_os = "macos")]
pub(crate) fn all(_page: u64) -> Vec<Process> {
    super::macos_ffi::list_pids()
        .into_iter()
        .filter_map(super::macos_ffi::one_process)
        .collect()
}

// поток показывается под своим процессом; память у них общая
#[cfg(target_os = "linux")]
fn thread(owner: &Process, tid: i32, page: u64) -> Option<Process> {
    let directory = format!("/proc/{}/task/{tid}", owner.pid);
    let stat = read_to_string(format!("{directory}/stat")).ok()?;
    let mut found = parse_stat(&stat, page)?;
    found.parent = owner.pid;
    found.user = owner.user;
    found.command = format!("{{{}}}", found.command);
    Some(found)
}

/// Потоки всех процессов, кроме главных: те уже в списке.
#[cfg(target_os = "linux")]
pub(crate) fn threads(processes: &[Process], page: u64) -> Vec<Process> {
    let mut out = Vec::new();
    for owner in processes.iter().filter(|p| p.threads > 1) {
        let Ok(tasks) = read_dir(format!("/proc/{}/task", owner.pid)) else {
            continue;
        };
        let ids = tasks
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok());
        let others = ids.filter(|&tid| tid != owner.pid);
        out.extend(others.filter_map(|tid| thread(owner, tid, page)));
    }
    out
}

/// На macOS `libproc` не отдаёт отдельные пользовательские потоки с BSD-полями.
#[cfg(target_os = "macos")]
pub(crate) fn threads(_processes: &[Process], _page: u64) -> Vec<Process> {
    Vec::new()
}

/// Имена пользователей по номерам.
pub(crate) fn users(passwd: &str) -> HashMap<u32, String> {
    let entry = |line: &str| {
        let mut fields = line.split(':');
        let name = fields.next()?;
        let id = fields.nth(1)?.parse().ok()?;
        Some((id, name.to_owned()))
    };
    passwd.lines().filter_map(entry).collect()
}

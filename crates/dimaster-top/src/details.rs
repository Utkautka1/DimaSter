//! Подробности процесса: пути, командная строка, порты и открытые файлы.
//! Чужие процессы система не показывает — об этом сказано прямо.

use std::collections::HashSet;
use std::fs::{read_dir, read_link, read_to_string};

use dimaster_i18n::tr;

use crate::process::Process;

// предел строк: у браузера открытых файлов тысячи
const MAX_FILES: usize = 500;

fn link(pid: i32, name: &str) -> String {
    match read_link(format!("/proc/{pid}/{name}")) {
        Ok(path) => path.to_string_lossy().into_owned(),
        Err(_) => tr("нет доступа"),
    }
}

fn open_files(pid: i32) -> Option<Vec<String>> {
    let entries = read_dir(format!("/proc/{pid}/fd")).ok()?.flatten();
    let paths = entries.filter_map(|e| read_link(e.path()).ok());
    let mut found: Vec<String> = paths.map(|p| p.to_string_lossy().into_owned()).collect();
    found.sort();
    found.dedup();
    Some(found)
}

/// Порт строки `/proc/net/*`, если сокет принадлежит процессу и ждёт связи.
pub(crate) fn listening(line: &str, sockets: &HashSet<&str>, udp: bool) -> Option<u16> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    // 0A — состояние LISTEN; у UDP состояний прослушивания нет
    let open = udp || *fields.get(3)? == "0A";
    if !open || !sockets.contains(fields.get(9)?) {
        return None;
    }
    let (_, port) = fields.get(1)?.rsplit_once(':')?;
    u16::from_str_radix(port, 16).ok()
}

fn ports(files: &[String]) -> Vec<String> {
    let sockets: HashSet<&str> = files
        .iter()
        .filter_map(|f| f.strip_prefix("socket:[")?.strip_suffix(']'))
        .collect();
    let mut found = Vec::new();
    for table in ["tcp", "tcp6", "udp", "udp6"] {
        let text = read_to_string(format!("/proc/net/{table}")).unwrap_or_default();
        let udp = table.starts_with("udp");
        let lines = text.lines().skip(1);
        let open = lines.filter_map(|l| listening(l, &sockets, udp));
        found.extend(open.map(|port| format!("{} {port}", &table[..3])));
    }
    found.sort();
    found.dedup();
    found
}

fn header(p: &Process, user: &str) -> Vec<String> {
    vec![
        format!("PID {}   PPID {}   USER {user}", p.pid, p.parent),
        format!("S {}   NI {}   THR {}", p.state, p.nice, p.threads),
        format!("exe: {}", link(p.pid, "exe")),
        format!("cwd: {}", link(p.pid, "cwd")),
        String::new(),
        p.command.clone(),
        String::new(),
    ]
}

pub(crate) fn lines(p: &Process, user: &str) -> Vec<String> {
    let mut out = header(p, user);
    let Some(files) = open_files(p.pid) else {
        out.push(format!("{}: {}", tr("Открытые файлы"), tr("нет доступа")));
        return out;
    };
    out.push(format!("{}: {}", tr("Порты"), ports(&files).join(", ")));
    out.push(String::new());
    out.push(format!("{}: {}", tr("Открытые файлы"), files.len()));
    out.extend(files.into_iter().take(MAX_FILES));
    out
}

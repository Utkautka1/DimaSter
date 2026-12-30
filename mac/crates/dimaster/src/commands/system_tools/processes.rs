//! Процессы по занятой памяти (замена `ps` и `procs`), с отбором по имени.

use std::io;

use dimaster_config::Tools;
use dimaster_i18n::tr;

use super::human;

#[derive(Debug)]
struct Process {
    id: u32,
    // резидентная память в байтах
    memory: u64,
    command: String,
}

// чужая командная строка может содержать управляющие последовательности
fn printable(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw).replace('\0', " ");
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(any(target_os = "linux", test))]
fn resident(status: &str) -> Option<u64> {
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    let kilobytes: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kilobytes * 1024)
}

/// Собирает запись процесса macOS из `pid`, резидентной памяти и пути `proc_pidpath`.
#[cfg(any(target_os = "macos", test))]
fn macos_process_entry(pid: i32, memory: u64, raw_path: &[u8]) -> Option<Process> {
    if pid <= 0 || memory == 0 {
        return None;
    }
    let end = raw_path
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(raw_path.len());
    let command = printable(&raw_path[..end]);
    if command.is_empty() {
        return None;
    }
    Some(Process {
        id: pid as u32,
        memory,
        command,
    })
}

// у потоков ядра памяти нет — они не показываются
#[cfg(target_os = "linux")]
fn read(id: u32) -> Option<Process> {
    let file = |name: &str| std::fs::read(format!("/proc/{id}/{name}")).ok();
    let memory = resident(&String::from_utf8_lossy(&file("status")?))?;
    let mut command = printable(&file("cmdline")?);
    if command.is_empty() {
        command = printable(&file("comm")?);
    }
    Some(Process {
        id,
        memory,
        command,
    })
}

#[cfg(target_os = "linux")]
fn all() -> io::Result<Vec<Process>> {
    let entries = std::fs::read_dir("/proc")?.flatten();
    let ids = entries.filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok());
    let own = std::process::id();
    Ok(ids.filter(|&id| id != own).filter_map(read).collect())
}

#[cfg(target_os = "macos")]
mod macos {
    use std::mem::{size_of, zeroed};

    use super::{Process, macos_process_entry};

    const PROC_PIDTASKINFO: libc::c_int = 4;
    const PROC_PIDPATHINFO_MAXSIZE: usize = 4096;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ProcTaskInfo {
        pti_virtual_size: u64,
        pti_resident_size: u64,
        _rest: [u8; 80],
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
        fn proc_pidpath(
            pid: libc::c_int,
            buffer: *mut libc::c_void,
            buffersize: u32,
        ) -> libc::c_int;
    }

    fn fetch_task_info(pid: i32) -> Option<ProcTaskInfo> {
        // SAFETY: нулевой буфер допустим для PROC_PIDTASKINFO.
        let mut info: ProcTaskInfo = unsafe { zeroed() };
        let size = size_of::<ProcTaskInfo>() as libc::c_int;
        // SAFETY: info действителен на size байт.
        let got = unsafe {
            proc_pidinfo(
                pid,
                PROC_PIDTASKINFO,
                0,
                (&mut info as *mut ProcTaskInfo).cast(),
                size,
            )
        };
        (got > 0).then_some(info)
    }

    fn read(pid: i32) -> Option<Process> {
        let info = fetch_task_info(pid)?;
        let mut path = [0u8; PROC_PIDPATHINFO_MAXSIZE];
        // SAFETY: path действителен на PROC_PIDPATHINFO_MAXSIZE байт.
        let len = unsafe {
            proc_pidpath(
                pid,
                path.as_mut_ptr().cast(),
                PROC_PIDPATHINFO_MAXSIZE as u32,
            )
        };
        let slice = if len > 0 {
            &path[..(len as usize).min(path.len())]
        } else {
            &[]
        };
        macos_process_entry(pid, info.pti_resident_size, slice)
    }

    pub(super) fn all() -> Vec<Process> {
        // SAFETY: NULL запрашивает количество PID.
        let count = unsafe { proc_listallpids(std::ptr::null_mut(), 0) };
        if count <= 0 {
            return Vec::new();
        }
        let mut pids = vec![0i32; (count as usize).saturating_add(64)];
        let bytes = (pids.len().saturating_mul(size_of::<i32>())) as libc::c_int;
        // SAFETY: pids выделен на bytes байт.
        let filled = unsafe { proc_listallpids(pids.as_mut_ptr().cast(), bytes) };
        if filled <= 0 {
            return Vec::new();
        }
        let own = std::process::id() as i32;
        pids.truncate(filled as usize);
        pids.into_iter()
            .filter(|&p| p > 0 && p != own)
            .filter_map(read)
            .collect()
    }
}

#[cfg(target_os = "macos")]
fn all() -> io::Result<Vec<Process>> {
    Ok(macos::all())
}

fn select(mut found: Vec<Process>, filter: &str) -> Vec<Process> {
    let wanted = filter.to_lowercase();
    found.retain(|p| p.command.to_lowercase().contains(&wanted));
    found.sort_by_key(|p| std::cmp::Reverse(p.memory));
    found
}

pub(crate) fn run(tools: &Tools, args: &[String]) -> io::Result<()> {
    let found = select(all()?, &args.join(" "));
    println!("{:>7}  {:>7}  {}", "PID", tr("память"), tr("команда"));
    // длинные командные строки обрезаются по ширине окна
    let width = crate::commands::pretty::width(tools.rows.max(100));
    for process in found.iter().take(tools.rows) {
        let command: String = process
            .command
            .chars()
            .take(width.saturating_sub(18))
            .collect();
        println!("{:>7}  {:>7}  {command}", process.id, human(process.memory));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(id: u32, memory: u64, command: &str) -> Process {
        Process {
            id,
            memory,
            command: command.into(),
        }
    }

    #[test]
    fn filters_sorts_and_cleans() {
        let found = vec![
            process(1, 5, "zsh"),
            process(2, 9, "ZSH -l"),
            process(3, 99, "vim"),
        ];
        let ids: Vec<u32> = select(found, "zsh").iter().map(|p| p.id).collect();
        assert_eq!(ids, [2, 1]);
        assert_eq!(printable(b"a\0\x1b[2J\0"), "a [2J");
        assert_eq!(resident("Name: x\nVmRSS:\t  2 kB"), Some(2048));
    }

    #[test]
    fn builds_macos_process_entry() {
        let entry = macos_process_entry(42, 4096, b"/usr/bin/vim\0extra").expect("entry");
        assert_eq!(
            (entry.id, entry.memory, entry.command.as_str()),
            (42, 4096, "/usr/bin/vim")
        );
        assert!(macos_process_entry(42, 0, b"/usr/bin/vim\0").is_none());
        assert!(macos_process_entry(0, 4096, b"/usr/bin/vim\0").is_none());
    }
}

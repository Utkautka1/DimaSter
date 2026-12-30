//! Подробности процесса: пути, командная строка, порты и открытые файлы.
//! Чужие процессы система не показывает — об этом сказано прямо.

#[cfg(any(target_os = "linux", test))]
use std::collections::HashSet;
#[cfg(target_os = "linux")]
use std::fs::{read_dir, read_link, read_to_string};

#[cfg(target_os = "linux")]
use dimaster_i18n::tr;

use crate::process::Process;

#[cfg(target_os = "linux")]
fn link(pid: i32, name: &str) -> String {
    match read_link(format!("/proc/{pid}/{name}")) {
        Ok(path) => path.to_string_lossy().into_owned(),
        Err(_) => tr("нет доступа"),
    }
}

#[cfg(target_os = "linux")]
fn open_files(pid: i32) -> Option<Vec<String>> {
    let entries = read_dir(format!("/proc/{pid}/fd")).ok()?.flatten();
    let paths = entries.filter_map(|e| read_link(e.path()).ok());
    let mut found: Vec<String> = paths.map(|p| p.to_string_lossy().into_owned()).collect();
    found.sort();
    found.dedup();
    Some(found)
}

/// Порт строки `/proc/net/*`, если сокет принадлежит процессу и ждёт связи.
#[cfg(any(target_os = "linux", test))]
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

/// Преобразует сетевой порт из `in_sockinfo.insi_lport` (big-endian) в строку `tcp/udp PORT`.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn format_socket_port(is_tcp: bool, tcp_state: i32, raw_lport: i32) -> Option<String> {
    // TSI_S_LISTEN == 1 в <netinet/tcp_fsm.h>
    if is_tcp && tcp_state != 1 {
        return None;
    }
    let port = u16::from_be((raw_lport as u32) as u16);
    if port == 0 {
        return None;
    }
    let proto = if is_tcp { "tcp" } else { "udp" };
    Some(format!("{proto} {port}"))
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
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

/// `most` — предел строк: у браузера открытых файлов тысячи.
#[cfg(target_os = "linux")]
pub(crate) fn lines(p: &Process, user: &str, most: usize) -> Vec<String> {
    let mut out = header(p, user);
    let Some(files) = open_files(p.pid) else {
        out.push(format!("{}: {}", tr("Открытые файлы"), tr("нет доступа")));
        return out;
    };
    out.push(format!("{}: {}", tr("Порты"), ports(&files).join(", ")));
    out.push(String::new());
    out.push(format!("{}: {}", tr("Открытые файлы"), files.len()));
    out.extend(files.into_iter().take(most));
    out
}

#[cfg(target_os = "macos")]
mod macos {
    use std::mem::{size_of, zeroed};

    use dimaster_i18n::tr;

    use super::format_socket_port;
    use crate::process::Process;

    const PROC_PIDLISTFDS: libc::c_int = 1;
    const PROC_PIDVNODEPATHINFO: libc::c_int = 9;
    const PROC_PIDFDVNODEPATHINFO: libc::c_int = 2;
    const PROC_PIDFDSOCKETINFO: libc::c_int = 3;
    const PROX_FDTYPE_VNODE: u32 = 1;
    const PROX_FDTYPE_SOCKET: u32 = 2;
    const SOCKINFO_TCP: libc::c_int = 2;
    const SOCKINFO_IN: libc::c_int = 1;
    const PATH_BUF_LEN: usize = 4096;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ProcFdInfo {
        proc_fd: i32,
        proc_fdtype: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct VnodePathBuf {
        // vnode_info_path: vnode_info (152) + vip_path (1024) = 1176 байт
        cdir_info: [u8; 152],
        cdir_path: [u8; 1024],
        rdir_info: [u8; 152],
        rdir_path: [u8; 1024],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FdVnodePathBuf {
        pfi: [u8; 8],
        vnode_info: [u8; 152],
        vip_path: [u8; 1024],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct SocketFdInfo {
        raw: [u8; 792],
    }

    unsafe extern "C" {
        fn proc_pidinfo(
            pid: libc::c_int,
            flavor: libc::c_int,
            arg: u64,
            buffer: *mut libc::c_void,
            buffersize: libc::c_int,
        ) -> libc::c_int;
        fn proc_pidfdinfo(
            pid: libc::c_int,
            fd: libc::c_int,
            flavor: libc::c_int,
            buffer: *mut libc::c_void,
            buffersize: libc::c_int,
        ) -> libc::c_int;
        fn proc_pidpath(
            pid: libc::c_int,
            buffer: *mut libc::c_void,
            buffersize: u32,
        ) -> libc::c_int;
    }

    fn c_text(bytes: &[u8]) -> String {
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    }

    fn exe_path(pid: i32) -> String {
        let mut buf = [0u8; PATH_BUF_LEN];
        // SAFETY: buf действителен на PATH_BUF_LEN байт.
        let len = unsafe { proc_pidpath(pid, buf.as_mut_ptr().cast(), PATH_BUF_LEN as u32) };
        if len <= 0 {
            return tr("нет доступа");
        }
        c_text(&buf[..(len as usize).min(buf.len())])
    }

    fn cwd_path(pid: i32) -> String {
        // SAFETY: нулевой буфер допустим для PROC_PIDVNODEPATHINFO.
        let mut info: VnodePathBuf = unsafe { zeroed() };
        let size = size_of::<VnodePathBuf>() as libc::c_int;
        // SAFETY: info выделен ровно на size байт.
        let got = unsafe {
            proc_pidinfo(
                pid,
                PROC_PIDVNODEPATHINFO,
                0,
                (&mut info as *mut VnodePathBuf).cast(),
                size,
            )
        };
        if got <= 0 {
            return tr("нет доступа");
        }
        let text = c_text(&info.cdir_path);
        if text.is_empty() {
            tr("нет доступа")
        } else {
            text
        }
    }

    fn list_fds(pid: i32) -> Option<Vec<ProcFdInfo>> {
        // SAFETY: NULL запрашивает нужный размер буфера в байтах.
        let needed = unsafe { proc_pidinfo(pid, PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
        if needed <= 0 {
            return None;
        }
        let cap = (needed as usize / size_of::<ProcFdInfo>()).saturating_add(16);
        let mut fds = vec![
            ProcFdInfo {
                proc_fd: 0,
                proc_fdtype: 0
            };
            cap
        ];
        let bytes = (fds.len().saturating_mul(size_of::<ProcFdInfo>())) as libc::c_int;
        // SAFETY: fds выделен ровно на bytes байт.
        let got = unsafe { proc_pidinfo(pid, PROC_PIDLISTFDS, 0, fds.as_mut_ptr().cast(), bytes) };
        if got <= 0 {
            return None;
        }
        fds.truncate(got as usize / size_of::<ProcFdInfo>());
        Some(fds)
    }

    fn fd_vnode_path(pid: i32, fd: i32) -> Option<String> {
        // SAFETY: нулевой буфер допустим для PROC_PIDFDVNODEPATHINFO.
        let mut buf: FdVnodePathBuf = unsafe { zeroed() };
        let size = size_of::<FdVnodePathBuf>() as libc::c_int;
        // SAFETY: buf действителен на size байт.
        let got = unsafe {
            proc_pidfdinfo(
                pid,
                fd,
                PROC_PIDFDVNODEPATHINFO,
                (&mut buf as *mut FdVnodePathBuf).cast(),
                size,
            )
        };
        if got <= 0 {
            return None;
        }
        let path = c_text(&buf.vip_path);
        (!path.is_empty()).then_some(path)
    }

    fn read_i32_le(bytes: &[u8], offset: usize) -> Option<i32> {
        let slice = bytes.get(offset..offset + 4)?;
        Some(i32::from_ne_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn fd_listen_port(pid: i32, fd: i32) -> Option<String> {
        // SAFETY: нулевой буфер допустим для PROC_PIDFDSOCKETINFO.
        let mut buf: SocketFdInfo = unsafe { zeroed() };
        let size = size_of::<SocketFdInfo>() as libc::c_int;
        // SAFETY: buf действителен на size байт.
        let got = unsafe {
            proc_pidfdinfo(
                pid,
                fd,
                PROC_PIDFDSOCKETINFO,
                (&mut buf as *mut SocketFdInfo).cast(),
                size,
            )
        };
        if got <= 0 {
            return None;
        }
        // Смещения в struct socket_fdinfo на macOS: soi_kind @ 8+144, in_sockinfo @ +24, tcpsi_state @ +168
        let kind = read_i32_le(&buf.raw, 152)?;
        let lport = read_i32_le(&buf.raw, 176)?;
        match kind {
            SOCKINFO_TCP => format_socket_port(true, read_i32_le(&buf.raw, 320)?, lport),
            SOCKINFO_IN => format_socket_port(false, 0, lport),
            _ => None,
        }
    }

    fn collect_fds(pid: i32, fds: &[ProcFdInfo]) -> (Vec<String>, Vec<String>) {
        let mut files = Vec::new();
        let mut open_ports = Vec::new();
        for entry in fds {
            match entry.proc_fdtype {
                PROX_FDTYPE_VNODE => files.extend(fd_vnode_path(pid, entry.proc_fd)),
                PROX_FDTYPE_SOCKET => open_ports.extend(fd_listen_port(pid, entry.proc_fd)),
                _ => {}
            }
        }
        files.sort();
        files.dedup();
        open_ports.sort();
        open_ports.dedup();
        (files, open_ports)
    }

    pub(super) fn lines(p: &Process, user: &str, most: usize) -> Vec<String> {
        let mut out = vec![
            format!("PID {}   PPID {}   USER {user}", p.pid, p.parent),
            format!("S {}   NI {}   THR {}", p.state, p.nice, p.threads),
            format!("exe: {}", exe_path(p.pid)),
            format!("cwd: {}", cwd_path(p.pid)),
            String::new(),
            p.command.clone(),
            String::new(),
        ];
        let Some(fds) = list_fds(p.pid) else {
            out.push(format!("{}: {}", tr("Открытые файлы"), tr("нет доступа")));
            return out;
        };
        let (files, open_ports) = collect_fds(p.pid, &fds);
        out.push(format!("{}: {}", tr("Порты"), open_ports.join(", ")));
        out.push(String::new());
        out.push(format!("{}: {}", tr("Открытые файлы"), files.len()));
        out.extend(files.into_iter().take(most));
        out
    }
}

/// `most` — предел строк: у браузера открытых файлов тысячи.
#[cfg(target_os = "macos")]
pub(crate) fn lines(p: &Process, user: &str, most: usize) -> Vec<String> {
    macos::lines(p, user, most)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_macos_listening_ports() {
        let port_8080_be = i32::from(8080u16.to_be());
        assert_eq!(
            format_socket_port(true, 1, port_8080_be).as_deref(),
            Some("tcp 8080")
        );
        assert_eq!(format_socket_port(true, 4, port_8080_be), None);
        assert_eq!(
            format_socket_port(false, 0, i32::from(5353u16.to_be())).as_deref(),
            Some("udp 5353")
        );
        assert_eq!(format_socket_port(false, 0, 0), None);
    }
}

//! FFI-обёртки macOS (`sysctl`, `mach`, `libproc`) для сбора метрик.
//!
//! Весь `unsafe` сосредоточен в этом файле и компилируется только на macOS;
//! разбор значений и формулы вынесены в `macos_parse` без `unsafe`.

use std::ffi::CString;
use std::mem::{size_of, zeroed};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use super::macos_parse::{
    ns_to_ticks, parse_boottime_uptime, parse_cpu_ticks, parse_loadavg_text, parse_netstat_ib,
    parse_pmset_batt, parse_proc_name, parse_proc_state, parse_swapusage, parse_vm_memory,
};
use super::process::Process;
use super::system::CpuTicks;

const PROC_PIDTASKALLINFO: libc::c_int = 2;
const PROC_PIDPATHINFO_MAXSIZE: usize = 4096;
const HOST_CPU_LOAD_INFO: libc::c_int = 3;
const HOST_VM_INFO64: libc::c_int = 4;
const HOST_CPU_LOAD_INFO_COUNT: u32 = 4;
const HOST_VM_INFO64_COUNT: u32 = 38;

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
    pti_threads_user: u64,
    pti_threads_system: u64,
    pti_policy: i32,
    pti_faults: i32,
    pti_pageins: i32,
    pti_cow_faults: i32,
    pti_messages_sent: i32,
    pti_messages_received: i32,
    pti_syscalls_mach: i32,
    pti_syscalls_unix: i32,
    pti_csw: i32,
    pti_threadnum: i32,
    pti_numrunning: i32,
    pti_priority: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ProcTaskAllInfo {
    pbsd: ProcBsdInfo,
    ptinfo: ProcTaskInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HostCpuLoadInfo {
    cpu_ticks: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VmStatistics64 {
    free_count: u32,
    active_count: u32,
    inactive_count: u32,
    wire_count: u32,
    zero_fill_count: u64,
    reactivations: u64,
    pageins: u64,
    pageouts: u64,
    faults: u64,
    cow_faults: u64,
    lookups: u64,
    hits: u64,
    purges: u64,
    purgeable_count: u32,
    speculative_count: u32,
    decompressions: u64,
    compressions: u64,
    swapins: u64,
    swapouts: u64,
    compressor_page_count: u32,
    throttled_count: u32,
    external_page_count: u32,
    internal_page_count: u32,
    total_uncompressed_pages_in_compressor: u64,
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
    fn proc_pidpath(pid: libc::c_int, buffer: *mut libc::c_void, buffersize: u32) -> libc::c_int;
    fn mach_host_self() -> u32;
    fn host_statistics(
        host_priv: u32,
        flavor: libc::c_int,
        host_info_out: *mut libc::c_int,
        host_info_out_cnt: *mut u32,
    ) -> libc::c_int;
    fn host_statistics64(
        host_priv: u32,
        flavor: libc::c_int,
        host_info_out: *mut libc::c_int,
        host_info_out_cnt: *mut u32,
    ) -> libc::c_int;
    fn host_page_size(host: u32, out_page_size: *mut usize) -> libc::c_int;
}

fn command_output(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .unwrap_or_default()
}

fn sysctl_u64(name: &str) -> Option<u64> {
    let key = CString::new(name).ok()?;
    let mut value: u64 = 0;
    let mut len = size_of::<u64>();
    // SAFETY: key завершён нулём, буфер value валиден на len байт.
    let rc = unsafe {
        libc::sysctlbyname(
            key.as_ptr(),
            (&mut value as *mut u64).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    (rc == 0).then_some(value)
}

/// Читает общие тики CPU через Mach `host_statistics(HOST_CPU_LOAD_INFO)`.
pub(crate) fn cpu_ticks() -> Vec<CpuTicks> {
    let mut info = HostCpuLoadInfo { cpu_ticks: [0; 4] };
    let mut count = HOST_CPU_LOAD_INFO_COUNT;
    // SAFETY: буфер info имеет размер HOST_CPU_LOAD_INFO_COUNT * 4 байт.
    let rc = unsafe {
        host_statistics(
            mach_host_self(),
            HOST_CPU_LOAD_INFO,
            (&mut info as *mut HostCpuLoadInfo).cast(),
            &mut count,
        )
    };
    if rc != 0 {
        return Vec::new();
    }
    let [user, system, idle, nice] = info.cpu_ticks;
    vec![parse_cpu_ticks(user, system, idle, nice)]
}

fn read_vm_stats() -> Option<(VmStatistics64, u64)> {
    let mut page_size: usize = 0;
    // SAFETY: указатели действительны, функция ядра пишет ровно один usize.
    let ps_rc = unsafe { host_page_size(mach_host_self(), &mut page_size) };
    // SAFETY: структура из нулей допустима для host_statistics64.
    let mut vm: VmStatistics64 = unsafe { zeroed() };
    let mut count = HOST_VM_INFO64_COUNT;
    // SAFETY: структура VmStatistics64 соответствует HOST_VM_INFO64_COUNT.
    let vm_rc = unsafe {
        host_statistics64(
            mach_host_self(),
            HOST_VM_INFO64,
            (&mut vm as *mut VmStatistics64).cast(),
            &mut count,
        )
    };
    (ps_rc == 0 && vm_rc == 0).then_some((vm, page_size as u64))
}

/// Читает общую и занятую память через `host_statistics64` и `hw.memsize`.
pub(crate) fn memory() -> (u64, u64) {
    let total = sysctl_u64("hw.memsize").unwrap_or(0);
    let Some((vm, page_size)) = read_vm_stats().filter(|_| total > 0) else {
        return (total, 0);
    };
    parse_vm_memory(
        u64::from(vm.active_count),
        u64::from(vm.wire_count),
        u64::from(vm.compressor_page_count),
        page_size,
        total,
    )
}

/// Читает использование swap через `sysctl -n vm.swapusage`.
pub(crate) fn swap() -> (u64, u64) {
    parse_swapusage(&command_output("sysctl", &["-n", "vm.swapusage"])).unwrap_or((0, 0))
}

/// Возвращает среднюю нагрузку через `sysctl -n vm.loadavg`.
pub(crate) fn loadavg() -> String {
    parse_loadavg_text(&command_output("sysctl", &["-n", "vm.loadavg"]))
}

/// Возвращает аптайм в секундах по `kern.boottime`.
pub(crate) fn uptime() -> u64 {
    let key = CString::new("kern.boottime");
    let Ok(key) = key else {
        return 0;
    };
    // SAFETY: нулевой timeval допустим для sysctlbyname.
    let mut tv: libc::timeval = unsafe { zeroed() };
    let mut len = size_of::<libc::timeval>();
    // SAFETY: указатели действительны и соответствуют len.
    let rc = unsafe {
        libc::sysctlbyname(
            key.as_ptr(),
            (&mut tv as *mut libc::timeval).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 {
        return 0;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    parse_boottime_uptime(tv.tv_sec.max(0) as u64, now)
}

/// Возвращает сетевые счётчики через `netstat -ibn`.
pub(crate) fn network() -> (u64, u64) {
    parse_netstat_ib(&command_output("netstat", &["-ibn"]))
}

/// Возвращает заряд батареи через `pmset -g batt`.
pub(crate) fn battery() -> Option<u64> {
    parse_pmset_batt(&command_output("pmset", &["-g", "batt"]))
}

/// Возвращает список всех PID в системе через `proc_listallpids`.
pub(crate) fn list_pids() -> Vec<i32> {
    // SAFETY: NULL-буфер запрашивает число PID.
    let count = unsafe { proc_listallpids(std::ptr::null_mut(), 0) };
    if count <= 0 {
        return Vec::new();
    }
    let mut pids = vec![0i32; (count as usize).saturating_add(64)];
    let bytes = (pids.len().saturating_mul(size_of::<i32>())) as libc::c_int;
    // SAFETY: буфер pids выделен ровно на bytes байт.
    let filled = unsafe { proc_listallpids(pids.as_mut_ptr().cast(), bytes) };
    if filled <= 0 {
        return Vec::new();
    }
    pids.truncate(filled as usize);
    pids.retain(|&pid| pid > 0);
    pids
}

fn read_proc_all_info(pid: i32) -> Option<ProcTaskAllInfo> {
    // SAFETY: нулевое состояние допустимо для C-структуры.
    let mut info: ProcTaskAllInfo = unsafe { zeroed() };
    let expected = size_of::<ProcTaskAllInfo>() as libc::c_int;
    // SAFETY: буфер info имеет размер expected.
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

fn read_proc_path(pid: i32) -> Vec<u8> {
    let mut path_buf = [0u8; PROC_PIDPATHINFO_MAXSIZE];
    // SAFETY: path_buf действителен на PROC_PIDPATHINFO_MAXSIZE байт.
    let len = unsafe {
        proc_pidpath(
            pid,
            path_buf.as_mut_ptr().cast(),
            PROC_PIDPATHINFO_MAXSIZE as u32,
        )
    };
    if len <= 0 {
        return Vec::new();
    }
    path_buf[..(len as usize).min(path_buf.len())].to_vec()
}

/// Читает сведения об одном процессе через `proc_pidinfo` и `proc_pidpath`.
pub(crate) fn one_process(pid: i32) -> Option<Process> {
    let info = read_proc_all_info(pid)?;
    let path_bytes = read_proc_path(pid);
    let comm_bytes: Vec<u8> = info.pbsd.pbi_name.iter().map(|&c| c as u8).collect();
    let ticks_ns = info
        .ptinfo
        .pti_total_user
        .saturating_add(info.ptinfo.pti_total_system);
    Some(Process {
        pid,
        parent: info.pbsd.pbi_ppid as i32,
        user: info.pbsd.pbi_uid,
        state: parse_proc_state(info.pbsd.pbi_status),
        nice: i64::from(info.pbsd.pbi_nice),
        threads: info.ptinfo.pti_threadnum.max(0) as u64,
        memory: info.ptinfo.pti_resident_size,
        ticks: ns_to_ticks(ticks_ns),
        started: info.pbsd.pbi_start_tvsec,
        cpu: 0.0,
        command: parse_proc_name(&path_bytes, &comm_bytes),
    })
}

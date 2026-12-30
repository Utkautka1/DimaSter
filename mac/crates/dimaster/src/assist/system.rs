//! Общая загрузка машины из `/proc` (Linux) и Mach/sysctl (macOS): её
//! показывает монитор, пока в терминале ничего не запущено.

use dimaster_i18n::tr;

/// Такты процессора с загрузки: всего и без простоя.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ticks {
    total: u64,
    busy: u64,
}

// первая строка `/proc/stat`: user nice system idle iowait irq softirq steal
#[cfg(any(target_os = "linux", test))]
fn parse_stat(stat: &str) -> Option<Ticks> {
    let line = stat.lines().next()?.strip_prefix("cpu ")?;
    // guest уже входит в user, поэтому берутся только первые восемь
    let numbers = line.split_whitespace().take(8).map(str::parse);
    let values: Vec<u64> = numbers.collect::<Result<_, _>>().ok()?;
    let total: u64 = values.iter().sum();
    let idle = values.get(3)? + values.get(4)?;
    Some(Ticks {
        total,
        busy: total - idle,
    })
}

// занято и всего, в КиБ; свободным считается и то, что ядро отдаст по запросу
#[cfg(any(target_os = "linux", test))]
fn parse_memory(meminfo: &str) -> Option<(u64, u64)> {
    let field = |name: &str| {
        let line = meminfo.lines().find_map(|l| l.strip_prefix(name))?;
        line.split_whitespace().next()?.parse::<u64>().ok()
    };
    let total = field("MemTotal:")?;
    Some((total.saturating_sub(field("MemAvailable:")?), total))
}

/// Переводит счётчики `host_cpu_load_info` macOS в структуру `Ticks`.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn ticks_from_host(user: u32, system: u32, idle: u32, nice: u32) -> Ticks {
    let busy = u64::from(user)
        .saturating_add(u64::from(system))
        .saturating_add(u64::from(nice));
    Ticks {
        total: busy.saturating_add(u64::from(idle)),
        busy,
    }
}

/// Переводит счётчики `vm_statistics64` и `hw.memsize` в `(used_kib, total_kib)`.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn memory_from_vm_stat(
    active: u64,
    wired: u64,
    compressed: u64,
    page_size: u64,
    total_bytes: u64,
) -> Option<(u64, u64)> {
    if total_bytes == 0 || page_size == 0 {
        return None;
    }
    let used_bytes = active
        .saturating_add(wired)
        .saturating_add(compressed)
        .saturating_mul(page_size)
        .min(total_bytes);
    Some((used_bytes / 1024, total_bytes / 1024))
}

// доля занятых тактов между двумя замерами, в процентах
fn load(before: Ticks, now: Ticks) -> Option<u64> {
    let total = now.total.checked_sub(before.total).filter(|&t| t > 0)?;
    Some(now.busy.saturating_sub(before.busy) * 100 / total)
}

fn memory_text((used, total): (u64, u64)) -> String {
    let gigabytes = |kib: u64| kib as f64 / (1024.0 * 1024.0);
    format!(
        "{:.1}/{:.1} {}",
        gigabytes(used),
        gigabytes(total),
        tr("ГБ")
    )
}

/// Добавляет `system_cpu` и `system_memory`; CPU — со второго замера.
#[cfg(target_os = "linux")]
pub(crate) fn sample(previous: &mut Option<Ticks>, facts: &mut Vec<(String, String)>) {
    let read = |path| std::fs::read_to_string(path).ok();
    let now = read("/proc/stat").and_then(|text| parse_stat(&text));
    if let Some(cpu) = previous.zip(now).and_then(|(b, n)| load(b, n)) {
        facts.push(("system_cpu".into(), cpu.to_string()));
    }
    *previous = now;
    if let Some(memory) = read("/proc/meminfo").and_then(|text| parse_memory(&text)) {
        facts.push(("system_memory".into(), memory_text(memory)));
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::CString;
    use std::mem::{size_of, zeroed};

    use super::{Ticks, memory_from_vm_stat, ticks_from_host};

    const HOST_CPU_LOAD_INFO: libc::c_int = 3;
    const HOST_VM_INFO64: libc::c_int = 4;
    const HOST_CPU_LOAD_INFO_COUNT: u32 = 4;
    const HOST_VM_INFO64_COUNT: u32 = 38;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct VmStats64 {
        free_count: u32,
        active_count: u32,
        inactive_count: u32,
        wire_count: u32,
        _pad: [u64; 15],
        _pad2: [u32; 2],
        _pad3: [u64; 3],
        compressor_page_count: u32,
        _tail: [u32; 3],
        _tail2: u64,
    }

    unsafe extern "C" {
        fn mach_host_self() -> u32;
        fn host_statistics(
            host: u32,
            flavor: libc::c_int,
            out: *mut libc::c_int,
            count: *mut u32,
        ) -> libc::c_int;
        fn host_statistics64(
            host: u32,
            flavor: libc::c_int,
            out: *mut libc::c_int,
            count: *mut u32,
        ) -> libc::c_int;
        fn host_page_size(host: u32, out_page_size: *mut usize) -> libc::c_int;
    }

    pub(super) fn cpu_ticks() -> Option<Ticks> {
        let mut ticks = [0u32; 4];
        let mut count = HOST_CPU_LOAD_INFO_COUNT;
        // SAFETY: ticks имеет длину HOST_CPU_LOAD_INFO_COUNT * 4 байт.
        let rc = unsafe {
            host_statistics(
                mach_host_self(),
                HOST_CPU_LOAD_INFO,
                ticks.as_mut_ptr().cast(),
                &mut count,
            )
        };
        (rc == 0).then(|| ticks_from_host(ticks[0], ticks[1], ticks[2], ticks[3]))
    }

    fn total_memory_bytes() -> Option<u64> {
        let key = CString::new("hw.memsize").ok()?;
        let mut total: u64 = 0;
        let mut len = size_of::<u64>();
        // SAFETY: key завершён нулём, буфер total соответствует len.
        let rc = unsafe {
            libc::sysctlbyname(
                key.as_ptr(),
                (&mut total as *mut u64).cast(),
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        (rc == 0).then_some(total)
    }

    pub(super) fn memory_kib() -> Option<(u64, u64)> {
        let total = total_memory_bytes()?;
        let mut page_size: usize = 0;
        // SAFETY: указатель page_size действителен.
        if unsafe { host_page_size(mach_host_self(), &mut page_size) } != 0 {
            return None;
        }
        // SAFETY: нулевая структура допустима для host_statistics64.
        let mut vm: VmStats64 = unsafe { zeroed() };
        let mut count = HOST_VM_INFO64_COUNT;
        // SAFETY: буфер vm соответствует HOST_VM_INFO64_COUNT.
        let rc = unsafe {
            host_statistics64(
                mach_host_self(),
                HOST_VM_INFO64,
                (&mut vm as *mut VmStats64).cast(),
                &mut count,
            )
        };
        if rc != 0 {
            return None;
        }
        memory_from_vm_stat(
            u64::from(vm.active_count),
            u64::from(vm.wire_count),
            u64::from(vm.compressor_page_count),
            page_size as u64,
            total,
        )
    }
}

/// Добавляет `system_cpu` и `system_memory`; CPU — со второго замера.
#[cfg(target_os = "macos")]
pub(crate) fn sample(previous: &mut Option<Ticks>, facts: &mut Vec<(String, String)>) {
    let now = macos::cpu_ticks();
    if let Some(cpu) = previous.zip(now).and_then(|(b, n)| load(b, n)) {
        facts.push(("system_cpu".into(), cpu.to_string()));
    }
    *previous = now;
    if let Some(memory) = macos::memory_kib() {
        facts.push(("system_memory".into(), memory_text(memory)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_is_counted_between_samples() {
        let before = parse_stat("cpu  10 0 10 70 10 0 0 0 5 0\ncpu0 1").expect("stat");
        let after = parse_stat("cpu  40 0 30 110 20 0 0 0 5 0").expect("stat");
        assert_eq!(load(before, after), Some(50));
        assert_eq!(load(after, after), None);
        let memory = "MemTotal: 8000 kB\nMemFree: 10 kB\nMemAvailable: 6000 kB\n";
        assert_eq!(parse_memory(memory), Some((2000, 8000)));
    }

    #[test]
    fn macos_helpers_compute_ticks_and_memory() {
        let before = ticks_from_host(10, 10, 80, 0);
        let after = ticks_from_host(40, 20, 120, 20);
        assert_eq!(load(before, after), Some(60));
        assert_eq!(
            memory_from_vm_stat(100, 50, 50, 4096, 1024 * 1024),
            Some((800, 1024))
        );
        assert_eq!(memory_from_vm_stat(10, 10, 10, 4096, 0), None);
    }
}

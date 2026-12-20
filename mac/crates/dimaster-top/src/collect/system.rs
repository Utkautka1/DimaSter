//! Показатели всей системы из `/proc` и `/sys`. Чего ядро не отдаёт, того на
//! экране нет.

#[cfg(target_os = "linux")]
use std::fs::{read_dir, read_to_string};
#[cfg(target_os = "linux")]
use std::path::Path;

/// Занятое и всё время ядра в тиках.
pub(crate) type CpuTicks = (u64, u64);

#[derive(Debug, Default)]
pub(crate) struct System {
    /// Первый элемент — все ядра вместе.
    pub(crate) cpus: Vec<CpuTicks>,
    // мегагерцы по ядрам
    pub(crate) mhz: Vec<u64>,
    pub(crate) temperature: Option<f64>,
    // байты: всего и занято
    pub(crate) memory: (u64, u64),
    pub(crate) swap: (u64, u64),
    pub(crate) load: String,
    pub(crate) uptime: u64,
    /// Принято и отдано байт с загрузки.
    pub(crate) network: (u64, u64),
    /// Прочитано и записано байт с загрузки.
    pub(crate) disk_io: (u64, u64),
    pub(crate) root: (u64, u64),
    pub(crate) battery: Option<u64>,
}

#[cfg(target_os = "linux")]
fn read(path: impl AsRef<Path>) -> String {
    read_to_string(path).unwrap_or_default()
}

#[cfg(any(target_os = "linux", test))]
fn number(text: &str) -> u64 {
    text.trim().parse().unwrap_or(0)
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn cpu_ticks(stat: &str) -> Vec<CpuTicks> {
    let lines = stat.lines().take_while(|l| l.starts_with("cpu"));
    let ticks = lines.map(|line| {
        let values: Vec<u64> = line
            .split_whitespace()
            .skip(1)
            .take(8)
            .map(number)
            .collect();
        let total: u64 = values.iter().sum();
        // idle и iowait — простой
        let idle: u64 = values.iter().skip(3).take(2).sum();
        (total - idle, total)
    });
    ticks.collect()
}

#[cfg(target_os = "linux")]
fn field(meminfo: &str, name: &str) -> u64 {
    let line = meminfo.lines().find_map(|l| l.strip_prefix(name));
    let kilobytes = line.and_then(|l| l.split_whitespace().next());
    kilobytes.map_or(0, number) * 1024
}

#[cfg(target_os = "linux")]
fn memory(info: &mut System) {
    let text = read("/proc/meminfo");
    let total = field(&text, "MemTotal:");
    info.memory = (total, total.saturating_sub(field(&text, "MemAvailable:")));
    let swap = field(&text, "SwapTotal:");
    info.swap = (swap, swap.saturating_sub(field(&text, "SwapFree:")));
}

#[cfg(target_os = "linux")]
fn frequencies(cores: usize) -> Vec<u64> {
    let path = |n| format!("/sys/devices/system/cpu/cpu{n}/cpufreq/scaling_cur_freq");
    (0..cores).map(|n| number(&read(path(n))) / 1000).collect()
}

#[cfg(target_os = "linux")]
fn temperature() -> Option<f64> {
    let sensors = read_dir("/sys/class/hwmon").ok()?.flatten();
    let cpu = sensors.map(|e| e.path()).find(|path| {
        let name = read(path.join("name"));
        ["coretemp", "k10temp", "zenpower", "cpu_thermal"].contains(&name.trim())
    })?;
    let value = number(&read(cpu.join("temp1_input")));
    (value > 0).then_some(value as f64 / 1000.0)
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn network(dev: &str) -> (u64, u64) {
    let lines = dev.lines().filter_map(|l| l.split_once(':'));
    lines
        .filter(|(name, _)| name.trim() != "lo")
        .fold((0, 0), |sum, (_, rest)| {
            let values: Vec<u64> = rest.split_whitespace().map(number).collect();
            let at = |i: usize| values.get(i).copied().unwrap_or(0);
            (sum.0 + at(0), sum.1 + at(8))
        })
}

// только целые устройства; разделы и виртуальные посчитались бы дважды
#[cfg(target_os = "linux")]
fn disk_io() -> (u64, u64) {
    let Ok(devices) = read_dir("/sys/block") else {
        return (0, 0);
    };
    let real = devices.flatten().filter(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        !["loop", "ram", "zram", "dm-", "md"]
            .iter()
            .any(|p| name.starts_with(p))
    });
    real.fold((0, 0), |sum, device| {
        let stat = read(device.path().join("stat"));
        let values: Vec<u64> = stat.split_whitespace().map(number).collect();
        let sectors = |i: usize| values.get(i).copied().unwrap_or(0) * 512;
        (sum.0 + sectors(2), sum.1 + sectors(6))
    })
}

fn root_space() -> (u64, u64) {
    // SAFETY: структура из нулей допустима
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: путь завершён нулём, структуру заполняет ядро
    if unsafe { libc::statvfs(c"/".as_ptr(), &mut stat) } != 0 {
        return (0, 0);
    }
    let frsize: u64 = stat.f_frsize;
    #[cfg(target_os = "macos")]
    let (blocks, bavail) = (u64::from(stat.f_blocks), u64::from(stat.f_bavail));
    #[cfg(not(target_os = "macos"))]
    let (blocks, bavail) = (stat.f_blocks, stat.f_bavail);
    let total = blocks.saturating_mul(frsize);
    (total, total.saturating_sub(bavail.saturating_mul(frsize)))
}

#[cfg(target_os = "linux")]
fn battery() -> Option<u64> {
    let supplies = read_dir("/sys/class/power_supply").ok()?.flatten();
    let mut batteries = supplies.filter(|e| e.file_name().to_string_lossy().starts_with("BAT"));
    let text = read(batteries.next()?.path().join("capacity"));
    text.trim().parse().ok()
}

#[cfg(target_os = "linux")]
pub(crate) fn sample() -> System {
    let cpus = cpu_ticks(&read("/proc/stat"));
    let mut info = System {
        mhz: frequencies(cpus.len().saturating_sub(1)),
        cpus,
        temperature: temperature(),
        load: read("/proc/loadavg")
            .split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" "),
        uptime: number(read("/proc/uptime").split('.').next().unwrap_or_default()),
        network: network(&read("/proc/net/dev")),
        disk_io: disk_io(),
        root: root_space(),
        battery: battery(),
        ..System::default()
    };
    memory(&mut info);
    info
}

#[cfg(target_os = "macos")]
pub(crate) fn sample() -> System {
    System {
        cpus: super::macos_ffi::cpu_ticks(),
        memory: super::macos_ffi::memory(),
        swap: super::macos_ffi::swap(),
        load: super::macos_ffi::loadavg(),
        uptime: super::macos_ffi::uptime(),
        network: super::macos_ffi::network(),
        root: root_space(),
        battery: super::macos_ffi::battery(),
        ..System::default()
    }
}

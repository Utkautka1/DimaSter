#![forbid(unsafe_code)]
//! Чистые парсеры выводов и структур macOS для `dimaster-top`.
//!
//! Вынесены в отдельный модуль без `unsafe`, чтобы разбираться и покрываться
//! тестами на Linux CI так же, как и на самом macOS.

use super::system::CpuTicks;

/// Переводит байты пути и имени процесса macOS в безопасную строку без управляющих символов.
pub(crate) fn parse_proc_name(path_bytes: &[u8], comm_bytes: &[u8]) -> String {
    let from_path = c_bytes_to_string(path_bytes);
    if !from_path.is_empty() {
        return from_path;
    }
    c_bytes_to_string(comm_bytes)
}

/// Отрезает хвост после первого нуля и удаляет управляющие символы.
pub(crate) fn c_bytes_to_string(raw: &[u8]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let text = String::from_utf8_lossy(&raw[..end]);
    let safe: String = text.chars().filter(|c| !c.is_control()).collect();
    safe.trim().to_owned()
}

/// Переводит код состояния процесса BSD (`SIDL..SZOMB`) в символ Linux-вида.
pub(crate) fn parse_proc_state(status: u32) -> char {
    match status {
        1 => 'I',
        2 => 'R',
        3 => 'S',
        4 => 'T',
        5 => 'Z',
        _ => '?',
    }
}

/// Складывает тики CPU из `host_cpu_load_info` (user, system, idle, nice).
pub(crate) fn parse_cpu_ticks(user: u32, system: u32, idle: u32, nice: u32) -> CpuTicks {
    let busy = u64::from(user)
        .saturating_add(u64::from(system))
        .saturating_add(u64::from(nice));
    let total = busy.saturating_add(u64::from(idle));
    (busy, total)
}

/// Считает занятую и полную память из счётчиков `vm_statistics64` (active, wired, compressed).
pub(crate) fn parse_vm_memory(
    active: u64,
    wired: u64,
    compressed: u64,
    page_size: u64,
    total_bytes: u64,
) -> (u64, u64) {
    let used_pages = active.saturating_add(wired).saturating_add(compressed);
    let used = used_pages.saturating_mul(page_size).min(total_bytes);
    (total_bytes, used)
}

/// Разбирает строку `sysctl -n vm.loadavg` вида `{ 1.23 1.45 1.67 }`.
pub(crate) fn parse_loadavg_text(text: &str) -> String {
    text.trim()
        .trim_matches(|c| c == '{' || c == '}')
        .split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Вычисляет аптайм в секундах из времени загрузки `kern.boottime`.
pub(crate) fn parse_boottime_uptime(boot_sec: u64, now_sec: u64) -> u64 {
    now_sec.saturating_sub(boot_sec)
}

/// Разбирает процент заряда из вывода `pmset -g batt`.
pub(crate) fn parse_pmset_batt(text: &str) -> Option<u64> {
    let token = text
        .split_whitespace()
        .find(|word| word.trim_end_matches(';').ends_with('%'))?;
    let digits = token.trim_end_matches(';').trim_end_matches('%');
    digits.parse::<u64>().ok().filter(|&pct| pct <= 100)
}

/// Разбирает `sysctl -n vm.swapusage` (`total = 2048.00M  used = 512.00M  free = ...`).
pub(crate) fn parse_swapusage(text: &str) -> Option<(u64, u64)> {
    let total = parse_size_kv(text, "total =")?;
    let used = parse_size_kv(text, "used =")?;
    Some((total, used))
}

fn parse_size_kv(text: &str, key: &str) -> Option<u64> {
    let rest = text.split_once(key)?.1.trim_start();
    let token = rest.split_whitespace().next()?;
    let (num, unit) = parse_number_unit(token)?;
    let mult = match unit {
        'G' => 1024.0 * 1024.0 * 1024.0,
        'M' => 1024.0 * 1024.0,
        'K' => 1024.0,
        _ => 1.0,
    };
    Some((num * mult).max(0.0) as u64)
}

fn parse_number_unit(token: &str) -> Option<(f64, char)> {
    let unit = token.chars().last().filter(|c| c.is_ascii_alphabetic())?;
    let digits = &token[..token.len().saturating_sub(unit.len_utf8())];
    let value = digits.parse::<f64>().ok().filter(|v| v.is_finite())?;
    Some((value, unit.to_ascii_uppercase()))
}

/// Суммирует полученные и отправленные байты по физическим интерфейсам из `netstat -ibn`.
pub(crate) fn parse_netstat_ib(text: &str) -> (u64, u64) {
    let mut seen = Vec::new();
    text.lines().skip(1).fold((0u64, 0u64), |(rx, tx), line| {
        let Some((name, ib, ob)) = parse_netstat_line(line) else {
            return (rx, tx);
        };
        if seen.contains(&name) {
            return (rx, tx);
        }
        seen.push(name);
        (rx.saturating_add(ib), tx.saturating_add(ob))
    })
}

fn parse_netstat_line(line: &str) -> Option<(&str, u64, u64)> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let &name = fields.first()?;
    if name.starts_with("lo") || !fields.get(2).is_some_and(|n| n.starts_with("<Link#")) {
        return None;
    }
    // Формат Link-строки в macOS: Name Mtu Network Address Ipkts Ierrs Ibytes Opkts Oerrs Obytes
    let ibytes = fields.get(6)?.parse::<u64>().ok()?;
    let obytes = fields
        .get(9)
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    Some((name, ibytes, obytes))
}

/// Переводит наносекунды CPU из `proc_taskinfo` в сотые доли секунды (тики).
pub(crate) fn ns_to_ticks(ns: u64) -> u64 {
    ns / 10_000_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_helpers_and_cpu_memory() {
        assert_eq!(parse_proc_name(b"/bin/zsh\0x", b"zsh\0"), "/bin/zsh");
        assert_eq!(parse_proc_name(b"\0", b"kernel\x07\0"), "kernel");
        assert_eq!(parse_proc_state(2), 'R');
        assert_eq!(parse_proc_state(5), 'Z');
        assert_eq!(parse_cpu_ticks(30, 10, 60, 0), (40, 100));
        assert_eq!(parse_vm_memory(10, 5, 5, 4096, 100_000), (100_000, 81_920));
        assert_eq!(ns_to_ticks(250_000_000), 25);
    }

    #[test]
    fn parses_load_uptime_battery_swap_and_net() {
        assert_eq!(parse_loadavg_text("{ 1.23 1.45 1.67 }\n"), "1.23 1.45 1.67");
        assert_eq!(parse_boottime_uptime(1000, 1360), 360);
        assert_eq!(parse_boottime_uptime(2000, 1000), 0);
        let batt = "Now drawing from 'Battery Power'\n -InternalBattery-0\t84%; discharging; 3:12 remaining";
        assert_eq!(parse_pmset_batt(batt), Some(84));
        let swap = "total = 2048.00M  used = 512.00M  free = 1536.00M  (encrypted)";
        assert_eq!(
            parse_swapusage(swap),
            Some((2048 * 1024 * 1024, 512 * 1024 * 1024))
        );
        let net = "Name Mtu Network Address Ipkts Ierrs Ibytes Opkts Oerrs Obytes\n\
                   lo0 16384 <Link#1> 0 0 999 0 0 999\n\
                   en0 1500 <Link#4> aa:bb 10 0 1024 5 0 2048\n\
                   en0 1500 <Link#4> aa:bb 10 0 9999 5 0 9999";
        assert_eq!(parse_netstat_ib(net), (1024, 2048));
    }
}

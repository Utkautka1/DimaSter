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

fn resident(status: &str) -> Option<u64> {
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    let kilobytes: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kilobytes * 1024)
}

// у потоков ядра памяти нет — они не показываются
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

fn all() -> io::Result<Vec<Process>> {
    let entries = std::fs::read_dir("/proc")?.flatten();
    let ids = entries.filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok());
    let own = std::process::id();
    Ok(ids.filter(|&id| id != own).filter_map(read).collect())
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
    // ширина берётся у shell: длинные командные строки не переносятся
    let width = std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok());
    let width: usize = width.unwrap_or(100);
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
}

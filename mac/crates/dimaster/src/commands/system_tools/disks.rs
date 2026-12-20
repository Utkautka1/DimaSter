//! Свободное место на подключённых дисках (замена `df` и `duf`).

use std::ffi::CString;
use std::io;

use dimaster_config::Tools;
use dimaster_i18n::tr;

use super::{bar, human};

// пробелы в путях `/proc/mounts` записаны как `\040`
#[cfg(any(target_os = "linux", test))]
fn unescape(path: &str) -> String {
    path.replace("\\040", " ")
        .replace("\\011", "\t")
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

/// Точки монтирования настоящих дисков, каждое устройство один раз.
#[cfg(any(target_os = "linux", test))]
fn mounts(table: &str, skipped: &[String]) -> Vec<String> {
    let mut seen = Vec::new();
    let mut found = Vec::new();
    for line in table.lines() {
        let mut fields = line.split_whitespace();
        let (Some(device), Some(point), Some(kind)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let real = device.starts_with('/') && !skipped.iter().any(|s| s == kind);
        if real && !seen.contains(&device) {
            seen.push(device);
            found.push(unescape(point));
        }
    }
    found
}

/// Разбирает вывод macOS `mount` (`/dev/disk3s1s1 on / (apfs, ...)`), оставляя уникальные устройства.
#[cfg(any(target_os = "macos", test))]
fn macos_mounts(output: &str, skipped: &[String]) -> Vec<String> {
    let mut seen = Vec::new();
    let mut found = Vec::new();
    for line in output.lines() {
        let Some((device, rest)) = line.split_once(" on ") else {
            continue;
        };
        let Some((point, meta)) = rest.rsplit_once(" (") else {
            continue;
        };
        let kind = meta.split([',', ')']).next().unwrap_or_default().trim();
        let real = device.starts_with('/') && !skipped.iter().any(|s| s == kind);
        if real && !seen.contains(&device) {
            seen.push(device);
            found.push(point.trim().to_owned());
        }
    }
    found
}

/// Всего и доступно пользователю, в байтах.
fn space(point: &str) -> Option<(u64, u64)> {
    let path = CString::new(point).ok()?;
    // SAFETY: структура из нулей допустима, ядро заполняет её целиком
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: путь — строка с нулём на конце, указатель на структуру действителен
    let status = unsafe { libc::statvfs(path.as_ptr(), &mut stat) };
    let block = stat.f_frsize as u64;
    (status == 0).then(|| {
        (
            (stat.f_blocks as u64).saturating_mul(block),
            (stat.f_bavail as u64).saturating_mul(block),
        )
    })
}

fn line(point: &str, (total, free): (u64, u64), tools: &Tools) -> String {
    let used = total.saturating_sub(free);
    let part = used as f64 / total.max(1) as f64;
    format!(
        "{} {:>3.0}%  {:>6} / {:<6} {:>6}  {point}",
        bar(part, tools),
        part * 100.0,
        human(used),
        human(total),
        human(free),
    )
}

fn mount_points(skipped: &[String]) -> io::Result<Vec<String>> {
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("mount").output()?;
        let table = String::from_utf8_lossy(&out.stdout);
        Ok(macos_mounts(&table, skipped))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let table = std::fs::read_to_string("/proc/mounts")?;
        Ok(mounts(&table, skipped))
    }
}

pub(crate) fn run(tools: &Tools) -> io::Result<()> {
    let points = mount_points(&tools.skipped_filesystems)?;
    let width = tools.bar_width;
    println!(
        "{:width$} {}",
        "",
        tr("занято    использовано / всего  свободно  где")
    );
    for point in points {
        if let Some(found) = space(&point).filter(|f| f.0 > 0) {
            println!("{}", line(&point, found, tools));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_real_devices_once() {
        let table = "proc /proc proc rw\n/dev/a / btrfs rw\n/dev/a /home btrfs rw\n\
                     /dev/b /mnt/my\\040disk ext4 rw\n/dev/loop0 /snap squashfs ro";
        assert_eq!(mounts(table, &["squashfs".into()]), ["/", "/mnt/my disk"]);
        assert!(space("/").is_some_and(|(total, free)| total >= free));
    }

    #[test]
    fn parses_macos_mount_table() {
        let table = "/dev/disk3s1s1 on / (apfs, sealed, local, read-only)\n\
                     /dev/disk3s1s1 on /dup (apfs, local)\n\
                     devfs on /dev (devfs, local, nobrowse)\n\
                     /dev/disk4s1 on /Volumes/My Disk (exfat, local)\n\
                     /dev/disk5s1 on /Volumes/Skip (squashfs, local)";
        assert_eq!(
            macos_mounts(table, &["squashfs".into()]),
            ["/", "/Volumes/My Disk"]
        );
    }
}

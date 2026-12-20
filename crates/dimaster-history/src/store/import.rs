//! Импорт существующей истории из Atuin (`history.db`) и `~/.zsh_history`.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use super::{NewEntry, Store};

/// Импортирует записи из SQLite-базы Atuin (только чтение).
///
/// Возвращает количество реально добавленных новых записей.
pub fn import_atuin(store: &Store, atuin_db: &Path) -> rusqlite::Result<usize> {
    let src = Connection::open_with_flags(atuin_db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut stmt = src.prepare(
        "SELECT timestamp, duration, exit, command, cwd, session, hostname, COALESCE(shell, 'zsh')
         FROM history WHERE deleted_at IS NULL",
    )?;
    let rows = stmt.query_map([], map_atuin_row)?;
    let mut imported = 0usize;
    for entry in rows.flatten() {
        if store.record(&entry).unwrap_or(false) {
            imported += 1;
        }
    }
    Ok(imported)
}

fn normalize_host(raw: String) -> String {
    if !raw.contains('@')
        && let Some((host, user)) = raw.split_once(':')
    {
        return format!("{user}@{host}");
    }
    raw
}

fn map_atuin_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<NewEntry> {
    let ts_ns: i64 = r.get(0)?;
    let dur_ns: i64 = r.get(1)?;
    let raw_host: String = r.get(6)?;
    Ok(NewEntry {
        timestamp: ts_ns / 1_000_000_000,
        duration_ms: dur_ns / 1_000_000,
        exit_code: r.get(2)?,
        command: r.get(3)?,
        cwd: r.get(4)?,
        session: r.get(5)?,
        hostname: normalize_host(raw_host),
        shell: r.get(7)?,
        output: None,
    })
}

/// Импортирует историю из файла `~/.zsh_history` (расширенный и обычный формат).
pub fn import_zsh_history(store: &Store, path: &Path, hostname: &str) -> std::io::Result<usize> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut imported = 0usize;
    for line in text.lines() {
        if let Some(entry) = parse_zsh_line(line, hostname)
            && store.record(&entry).unwrap_or(false)
        {
            imported += 1;
        }
    }
    Ok(imported)
}

/// Разбирает одну строку `: <timestamp>:<duration>;<command>` или обычную команду.
pub fn parse_zsh_line(line: &str, hostname: &str) -> Option<NewEntry> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix(": ")
        && let Some((meta, cmd)) = rest.split_once(';')
    {
        let mut parts = meta.split(':');
        let ts = parts.next()?.trim().parse::<i64>().ok()?;
        let dur_s = parts
            .next()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(0);
        return Some(make_zsh_entry(ts, dur_s * 1_000, cmd, hostname));
    }
    Some(make_zsh_entry(0, 0, trimmed, hostname))
}

fn make_zsh_entry(ts: i64, dur_ms: i64, cmd: &str, hostname: &str) -> NewEntry {
    NewEntry {
        timestamp: ts,
        duration_ms: dur_ms,
        exit_code: 0,
        command: cmd.to_owned(),
        cwd: String::new(),
        session: "zsh-import".to_owned(),
        hostname: hostname.to_owned(),
        shell: "zsh".to_owned(),
        output: None,
    }
}

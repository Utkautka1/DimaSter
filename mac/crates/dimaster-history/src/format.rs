//! Форматирование относительного времени, длительности и временных меток.

use std::time::{SystemTime, UNIX_EPOCH};

/// Текущее Unix-время в секундах.
pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Компактная строка длительности (`16ms`, `6s`, `2m`, `1h5m`).
pub fn duration(ms: i64) -> String {
    let ms = ms.max(0);
    if ms < 1_000 {
        return format!("{ms}ms");
    }
    let secs = ms / 1_000;
    if secs < 60 {
        return format!("{secs}s");
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins}m");
    }
    format!("{}h{}m", mins / 60, mins % 60)
}

/// Относительное время (`5m ago`, `2d ago`, `now`).
pub fn relative_age(ts_secs: i64, now: i64) -> String {
    let diff = now.saturating_sub(ts_secs).max(0);
    if diff < 60 {
        return format!("{diff}s ago");
    }
    let mins = diff / 60;
    if mins < 60 {
        return format!("{mins}m ago");
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{hours}h ago");
    }
    format!("{}d ago", hours / 24)
}

/// Форматирует Unix-секунды в `YYYY-MM-DD HH:MM:SS` (UTC без внешних крейтов).
pub fn timestamp(ts_secs: i64) -> String {
    let days = ts_secs.div_euclid(86_400);
    let secs = ts_secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = secs / 3_600;
    let min = (secs % 3_600) / 60;
    let sec = secs % 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{min:02}:{sec:02}")
}

// Алгоритм Howard Hinnant: перевод дней от эпохи 1970-01-01 в григорианскую дату.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

//! `dimaster disks`, `usage`, `processes`: что с местом и кто занял память.
//! Только чтение `/proc` и файловой системы.

pub(crate) mod disks;
pub(crate) mod processes;
pub(crate) mod usage;

/// Размер в двоичных единицах: `1.5G`.
pub(crate) fn human(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "K", "M", "G", "T"] {
        if value < 1024.0 || unit == "T" {
            let digits = usize::from(value < 10.0 && unit != "B");
            return format!("{value:.digits$}{unit}");
        }
        value /= 1024.0;
    }
    unreachable!("последняя единица всегда подходит")
}

/// Полоса заполнения для доли от 0 до 1.
pub(crate) fn bar(part: f64, tools: &dimaster_config::Tools) -> String {
    let width = tools.bar_width;
    let filled = (part.clamp(0.0, 1.0) * width as f64).round() as usize;
    format!(
        "{}{}",
        tools.bar_full.repeat(filled),
        tools.bar_empty.repeat(width - filled)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_bars() {
        assert_eq!(human(512), "512B");
        assert_eq!(human(1536), "1.5K");
        assert_eq!(human(200 << 30), "200G");
        let tools = dimaster_config::Tools {
            bar_width: 4,
            ..Default::default()
        };
        assert_eq!(bar(0.5, &tools), "██░░");
        assert_eq!(bar(7.0, &tools), "████");
    }
}

//! Строки палитры: заголовки разделов и колонки названия, пояснения и клавиш.

use dimaster_config::PaletteLayout;
use unicode_width::UnicodeWidthStr;

use super::Entry;

// слишком широкое название или пояснение уступают место остальному
const MAX_TITLE: usize = 38;
const MAX_DESCRIPTION: usize = 46;
// длинное название сужается до этого, чтобы пояснению осталось место
const TITLE_FLOOR: usize = 28;
const INDENT: &str = "   ";

/// Готовые строки и номер строки выбранной записи.
pub(crate) struct Rendered {
    pub(crate) lines: Vec<(String, bool)>,
    pub(crate) selected_line: usize,
}

fn fit(text: &str, width: usize) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if out.width() + ch.to_string().width() > width {
            break;
        }
        out.push(ch);
    }
    let cut = out.chars().count() < text.chars().count();
    if cut && width > 0 {
        out.pop();
        out.push('…');
    }
    let pad = width.saturating_sub(out.width());
    out + &" ".repeat(pad)
}

fn widest(entries: &[&Entry], text: impl Fn(&Entry) -> String) -> usize {
    entries.iter().map(|e| text(e).width()).max().unwrap_or(0)
}

struct Columns {
    title: usize,
    description: usize,
    keys: usize,
    icons: bool,
}

// ширина названия и пояснения в оставшемся месте: сначала сужается название,
// но не ниже `TITLE_FLOOR`, затем пояснение
fn share(title: usize, description: usize, room: usize) -> (usize, usize) {
    let both = title + 2 + description;
    if both <= room {
        return (title, description);
    }
    let over = both - room;
    let from_title = over.min(title.saturating_sub(TITLE_FLOOR));
    let narrowed = title - from_title;
    let description = description.saturating_sub(over - from_title);
    // пояснение короче нескольких знаков только мешает: тогда всё место названию
    match description < 6 {
        true => (title.min(room), 0),
        false => (narrowed, description),
    }
}

fn columns(entries: &[&Entry], layout: &PaletteLayout, total: usize) -> Columns {
    let icons = layout.show_icons && entries.iter().any(|e| !e.icon.is_empty());
    let icon_width = if icons { 2 } else { 0 };
    let keys = match layout.show_keys {
        true => widest(entries, |e| e.keys.clone()),
        false => 0,
    };
    // клавиши видны целиком всегда: остальное уступает им место
    let gap = if keys > 0 { 2 } else { 0 };
    let room = total.saturating_sub(INDENT.len() + keys + gap);
    let title = widest(entries, |e| e.title.clone()).min(MAX_TITLE) + icon_width;
    let wanted = match layout.show_descriptions {
        true => widest(entries, |e| e.description.clone()).min(MAX_DESCRIPTION),
        false => 0,
    };
    let (title, description) = share(title, wanted, room);
    Columns {
        title,
        description,
        keys,
        icons,
    }
}

fn row(entry: &Entry, c: &Columns, total: usize) -> String {
    let icon = match (c.icons, entry.icon.is_empty()) {
        (false, _) => String::new(),
        (true, true) => "  ".to_owned(),
        (true, false) => format!("{} ", entry.icon),
    };
    let name = fit(&format!("{icon}{}", entry.title), c.title);
    let note = match c.description {
        0 => String::new(),
        width => format!("  {}", fit(&entry.description, width)),
    };
    let left = format!("{INDENT}{name}{note}");
    let gap = total.saturating_sub(left.width() + c.keys);
    let keys = format!("{}{}", " ".repeat(gap), entry.keys);
    match c.keys {
        0 => left,
        _ => format!("{left}{keys}"),
    }
}

fn header(entry: &Entry, total: usize) -> String {
    let icon = match entry.section_icon.is_empty() {
        true => String::new(),
        false => format!("{} ", entry.section_icon),
    };
    let label = format!(" {icon}{} ", entry.section);
    let rule = "─".repeat(total.saturating_sub(label.width() + 2));
    format!("─{label}{rule}")
}

/// Строки для отобранных записей; `selected` — номер среди них.
pub(crate) fn render(
    entries: &[&Entry],
    selected: usize,
    layout: &PaletteLayout,
    total: usize,
) -> Rendered {
    // последний столбец остаётся свободным: край панели не режет текст
    let total = total.saturating_sub(1);
    let c = columns(entries, layout, total);
    let mut lines = Vec::new();
    let mut selected_line = 0;
    let mut section = None;
    for (index, entry) in entries.iter().enumerate() {
        let new = section != Some(&entry.section);
        if new && layout.show_headers && !entry.section.is_empty() {
            lines.push((header(entry, total), false));
        }
        section = Some(&entry.section);
        if index == selected {
            selected_line = lines.len();
        }
        lines.push((row(entry, &c, total), index == selected));
    }
    Rendered {
        lines,
        selected_line,
    }
}

#[cfg(test)]
mod tests {
    use dimaster_config::Action;

    use super::*;

    fn entry(section: &str, title: &str, keys: &str) -> Entry {
        Entry {
            section: section.into(),
            section_icon: String::new(),
            title: title.into(),
            description: "пояснение".into(),
            icon: String::new(),
            keys: keys.into(),
            action: Action::Copy,
        }
    }

    #[test]
    fn groups_by_section_and_aligns_keys_right() {
        let a = entry("Один", "Первый", "Ctrl+A");
        let b = entry("Два", "Второй", "");
        let shown = render(&[&a, &b], 1, &PaletteLayout::default(), 60);
        assert_eq!(shown.lines.len(), 4);
        assert!(shown.lines[0].0.contains("Один"));
        assert!(shown.lines[1].0.ends_with("Ctrl+A"));
        assert_eq!(shown.selected_line, 3);
        assert!(shown.lines[3].1);
        assert_eq!(shown.lines[1].0.width(), 59);
    }

    #[test]
    fn title_gives_way_to_the_description() {
        assert_eq!(share(38, 46, 200), (38, 46));
        assert_eq!(share(38, 46, 66), (28, 36));
        assert_eq!(share(20, 46, 40), (20, 18));
        assert_eq!(share(30, 46, 33), (30, 0));
    }

    #[test]
    fn narrow_panel_keeps_keys_whole_and_cuts_the_title() {
        let mut long = entry(
            "Один",
            "Копировать вывод последней команды",
            "Ctrl+Shift+Space",
        );
        long.description = String::new();
        let shown = render(&[&long], 0, &PaletteLayout::default(), 50);
        let line = &shown.lines[1].0;
        assert!(line.ends_with("Ctrl+Shift+Space"), "{line}");
        assert!(line.contains("…"), "{line}");
        assert!(line.width() <= 49, "{line}");
        let gap = line.trim_end_matches("Ctrl+Shift+Space");
        assert!(gap.ends_with("  "), "{line}");
    }
}

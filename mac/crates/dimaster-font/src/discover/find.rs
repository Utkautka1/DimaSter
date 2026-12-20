//! Выбор основного шрифта и поиск запасных для отсутствующих символов.

#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
use std::process::Command;

use fontdb::{Database, Family, ID, Query, Style, Weight};
use rustybuzz::ttf_parser;
use unicode_width::UnicodeWidthChar;

#[cfg(target_os = "macos")]
const MACOS_MONO_CANDIDATES: &[&str] = &["SF Mono", "Menlo", "Monaco", "Courier New"];

/// Имя семейства: из окружения, затем платформенный выбор, затем любое моноширинное.
pub(crate) fn default_family(db: &Database) -> Option<String> {
    std::env::var("DIMASTER_FONT")
        .ok()
        .filter(|name| !name.is_empty())
        .or_else(|| platform_monospace(db))
        .or_else(|| first_monospaced_family(db))
}

/// Выбирает первое установленное семейство из списка кандидатов (без учёта регистра).
#[cfg(any(target_os = "macos", test))]
pub(crate) fn pick_preferred_family(db: &Database, candidates: &[&str]) -> Option<String> {
    candidates
        .iter()
        .find_map(|candidate| find_exact_family(db, candidate))
}

#[cfg(any(target_os = "macos", test))]
fn find_exact_family(db: &Database, candidate: &str) -> Option<String> {
    db.faces()
        .flat_map(|face| face.families.iter())
        .find(|(name, _)| name.eq_ignore_ascii_case(candidate))
        .map(|(name, _)| name.clone())
}

fn first_monospaced_family(db: &Database) -> Option<String> {
    let face = db.faces().find(|f| f.monospaced)?;
    Some(face.families.first()?.0.clone())
}

#[cfg(target_os = "linux")]
fn platform_monospace(_db: &Database) -> Option<String> {
    fontconfig_monospace()
}

#[cfg(target_os = "macos")]
fn platform_monospace(db: &Database) -> Option<String> {
    pick_preferred_family(db, MACOS_MONO_CANDIDATES)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn platform_monospace(_db: &Database) -> Option<String> {
    None
}

// fc-match уважает пользовательские настройки fontconfig; без него обходимся сканом
#[cfg(target_os = "linux")]
fn fontconfig_monospace() -> Option<String> {
    let output = Command::new("fc-match")
        .args(["-f", "%{family[0]}", "monospace"])
        .output()
        .ok()?;
    let name = String::from_utf8(output.stdout).ok()?;
    (!name.is_empty()).then_some(name)
}

pub(crate) fn find_face(db: &Database, family: &str, bold: bool, italic: bool) -> Option<ID> {
    db.query(&Query {
        families: &[Family::Name(family), Family::Monospace],
        weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        style: if italic { Style::Italic } else { Style::Normal },
        ..Query::default()
    })
}

pub(crate) fn has_char(db: &Database, id: ID, ch: char) -> bool {
    db.with_face_data(id, |data, index| {
        ttf_parser::Face::parse(data, index).is_ok_and(|f| f.glyph_index(ch).is_some())
    })
    .unwrap_or(false)
}

// широкие символы из блоков пиктограмм имеют эмодзи-представление по умолчанию
pub(crate) fn is_emoji(ch: char) -> bool {
    let pictograph = matches!(ch, '\u{2300}'..='\u{2bff}') && ch.width() == Some(2);
    pictograph || matches!(ch, '\u{1f000}'..='\u{1faff}')
}

/// Цветной эмодзи-шрифт, в котором есть символ.
pub(crate) fn emoji_face(db: &Database, ch: char, pattern: &str) -> Option<ID> {
    let needle = if pattern.is_empty() { "Emoji" } else { pattern };
    let emoji = db.faces().filter(|f| f.post_script_name.contains(needle));
    emoji.map(|f| f.id).find(|&id| has_char(db, id, ch))
}

/// Шрифт с нужным символом: сначала моноширинные.
pub(crate) fn fallback_face(db: &Database, ch: char) -> Option<ID> {
    let mono = db.faces().filter(|f| f.monospaced);
    let rest = db.faces().filter(|f| !f.monospaced);
    mono.chain(rest)
        .map(|f| f.id)
        .find(|&id| has_char(db, id, ch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_preferred_family_returns_none_for_empty_db() {
        let db = Database::new();
        assert_eq!(pick_preferred_family(&db, &["SF Mono", "Menlo"]), None);
    }

    #[test]
    fn pick_preferred_family_respects_candidate_order_and_case() {
        let mut db = Database::new();
        db.load_system_fonts();
        let Some(first) = db
            .faces()
            .find_map(|f| f.families.first().map(|p| p.0.clone()))
        else {
            return;
        };
        let missing = "__dimaster_missing_font__";
        let lower = first.to_ascii_lowercase();
        let picked = pick_preferred_family(&db, &[missing, &lower]);
        assert_eq!(picked, Some(first));
    }

    #[test]
    fn pick_preferred_family_returns_none_for_empty_candidates() {
        let db = Database::new();
        assert_eq!(pick_preferred_family(&db, &[]), None);
    }
}

//! `dimaster jump <часть>`: самая частая папка, подходящая под запрос.

use std::io;
use std::path::Path;

use dimaster_i18n::tr;

use crate::storage::history_store::AssistStore;

/// Сначала ищется совпадение в имени самой папки, потом во всём пути.
fn best<'a>(dirs: &'a [(u32, String)], parts: &[String]) -> Option<&'a str> {
    let parts: Vec<String> = parts.iter().map(|p| p.to_lowercase()).collect();
    let all = |text: &str| parts.iter().all(|p| text.to_lowercase().contains(p));
    let named = |path: &str| {
        let name = Path::new(path).file_name().and_then(|n| n.to_str());
        let last = parts.last();
        name.zip(last)
            .is_some_and(|(n, l)| n.to_lowercase().contains(l))
            && all(path)
    };
    let existing = || {
        let paths = dirs.iter().map(|d| d.1.as_str());
        paths.filter(|p| Path::new(p).is_dir())
    };
    existing()
        .find(|p| named(p))
        .or_else(|| existing().find(|p| all(p)))
}

pub(crate) fn run(parts: &[String]) -> io::Result<()> {
    let store = AssistStore::load();
    let found = match parts {
        [path] if Path::new(path).is_dir() => Some(path.as_str()),
        _ => best(&store.dirs, parts),
    };
    let found = found.ok_or_else(|| io::Error::other(tr("папка не найдена")))?;
    println!("{found}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_name_beats_path() {
        let root = env!("CARGO_MANIFEST_DIR");
        let dirs = [(9, format!("{root}/src/modes")), (1, format!("{root}/src"))];
        assert_eq!(best(&dirs, &["SRC".into()]), Some(dirs[1].1.as_str()));
        assert_eq!(best(&dirs, &["modes".into()]), Some(dirs[0].1.as_str()));
        assert_eq!(best(&dirs, &["nothing".into()]), None);
    }
}

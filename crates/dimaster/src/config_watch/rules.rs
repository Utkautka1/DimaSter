//! Какие изменения файлов стоит перечитывать.

use std::path::{Path, PathBuf};

use dimaster_config::Editing;

pub(crate) struct Rules {
    // окончания имён файлов, которые перезагрузку не вызывают
    ignore: Vec<String>,
    // папки, события из которых пропускаются
    skip: Vec<String>,
    pub(crate) delay_ms: u64,
}

impl Rules {
    pub(crate) fn new(editing: &Editing) -> Self {
        Self {
            ignore: editing.ignore.clone(),
            skip: editing.skip.clone(),
            delay_ms: editing.reload_delay_ms,
        }
    }

    fn ignored(&self, path: &Path) -> bool {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let by_name = self.ignore.iter().any(|end| name.ends_with(end.as_str()));
        let by_folder = path
            .components()
            .any(|c| self.skip.iter().any(|s| c.as_os_str() == s.as_str()));
        by_name || by_folder
    }

    /// Хотя бы один путь события настоящий, а не временный или из резервной папки.
    pub(crate) fn relevant(&self, paths: &[PathBuf]) -> bool {
        paths.is_empty() || paths.iter().any(|p| !self.ignored(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_backups_and_editor_leftovers() {
        let rules = Rules::new(&Editing::default());
        let path = |p: &str| vec![PathBuf::from(p)];
        assert!(rules.relevant(&path("/c/dimaster/local.lua")));
        assert!(rules.relevant(&path("/c/dimaster/plugins/a.lua")));
        assert!(!rules.relevant(&path("/c/dimaster/local.lua.bak")));
        assert!(!rules.relevant(&path("/c/dimaster/backups/1/ui.lua")));
        assert!(!rules.relevant(&path("/c/dimaster/.local.lua.swp")));
    }
}

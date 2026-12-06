//! Фоны, поставляемые вместе с программой. Они раскладываются в папку фонов
//! один раз, пока её нет: дальше это обычные файлы пользователя, любой можно
//! удалить или заменить.

use std::io;
use std::path::Path;

struct BuiltIn {
    name: &'static str,
    picture: &'static [u8],
    style: &'static str,
}

macro_rules! built_in {
    ($name:literal) => {
        BuiltIn {
            name: $name,
            picture: include_bytes!(concat!("../../../../../assets/backgrounds/", $name, ".jpg")),
            style: include_str!(concat!(
                "../../../../../assets/backgrounds/",
                $name,
                ".style"
            )),
        }
    };
}

const ALL: [BuiltIn; 22] = [
    built_in!("arch-chan"),
    built_in!("aurora-window"),
    built_in!("autumn-tea"),
    built_in!("azure-blades"),
    built_in!("balcony-sunset"),
    built_in!("blue-city"),
    built_in!("comet"),
    built_in!("dark-forest"),
    built_in!("fantasy-hongkong"),
    built_in!("horizon"),
    built_in!("japanese-street"),
    built_in!("maid-cafe"),
    built_in!("neon-room"),
    built_in!("night-valley"),
    built_in!("rainy-city"),
    built_in!("silver-night"),
    built_in!("spring-river"),
    built_in!("starry-sea"),
    built_in!("sunflowers"),
    built_in!("sunny-street"),
    built_in!("violet-dream"),
    built_in!("water-knight"),
];

fn write(directory: &Path) -> io::Result<()> {
    std::fs::create_dir_all(directory)?;
    for background in &ALL {
        let path = directory.join(background.name);
        std::fs::write(path.with_extension("jpg"), background.picture)?;
        std::fs::write(path.with_extension("style"), background.style)?;
    }
    Ok(())
}

/// Существующую папку не трогает: там уже выбор пользователя.
pub(super) fn seed(directory: &Path) {
    if directory.exists() {
        return;
    }
    if let Err(e) = write(directory) {
        log::warn!("{}: {e}", directory.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_once_and_keeps_user_choice() {
        let root = std::env::temp_dir().join(format!("dimaster-seed-{}", std::process::id()));
        seed(&root);
        let first = root.join(ALL[0].name).with_extension("jpg");
        assert!(first.is_file() && dimaster_config::style(ALL[0].style.trim()).is_some());
        std::fs::remove_file(&first).expect("удаление");
        seed(&root);
        assert!(!first.exists());
        std::fs::remove_dir_all(root).expect("уборка");
    }
}

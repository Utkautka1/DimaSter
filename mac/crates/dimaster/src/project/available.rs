//! Какие из команд проекта можно запустить: программы, которых нет в системе,
//! в список не попадают. Ищем в `PATH` и в обычных папках установки, потому
//! что окно могло получить `PATH` без дополнений из `.zshrc`.

use std::path::{Path, PathBuf};

// куда менеджеры и установщики кладут программы, если `PATH` их не знает
const EXTRA: [&str; 9] = [
    ".cargo/bin",
    ".local/bin",
    "go/bin",
    ".bun/bin",
    ".deno/bin",
    ".dotnet/tools",
    ".nix-profile/bin",
    ".local/share/mise/shims",
    ".asdf/shims",
];

/// Папки поиска: `PATH`, затем обычные места под домашней папкой.
pub(crate) fn search_dirs() -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.extend(EXTRA.iter().map(|d| Path::new(&home).join(d)));
    }
    dirs.extend(["/usr/local/go/bin", "/snap/bin"].map(PathBuf::from));
    dirs
}

// команда может состоять из нескольких: `nasm … && ld …`
fn programs(command: &str) -> Vec<&str> {
    let parts = command.split("&&");
    parts.filter_map(|p| p.split_whitespace().next()).collect()
}

fn found(program: &str, directory: &Path, dirs: &[PathBuf]) -> bool {
    // `./gradlew`, `bin/rails`, `vendor/bin/phpunit` лежат в самом проекте
    if program.contains('/') {
        return directory.join(program).is_file();
    }
    dirs.iter().any(|d| d.join(program).is_file())
}

/// Можно ли запустить команду: все её программы найдены.
pub(crate) fn runnable(command: &str, directory: &Path, dirs: &[PathBuf]) -> bool {
    programs(command).iter().all(|p| found(p, directory, dirs))
}

/// Имена программ, которых не нашлось, без повторов.
pub(crate) fn missing(commands: &[String], directory: &Path, dirs: &[PathBuf]) -> Vec<String> {
    let mut names: Vec<String> = commands
        .iter()
        .flat_map(|c| programs(c))
        .filter(|p| !found(p, directory, dirs))
        .map(str::to_owned)
        .collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_every_program_of_a_command() {
        let root = std::env::temp_dir().join(format!("dimaster-avail-{}", std::process::id()));
        std::fs::create_dir_all(root.join("bin")).expect("папка");
        std::fs::write(root.join("bin/nasm"), "").expect("файл");
        std::fs::write(root.join("gradlew"), "").expect("файл");
        let dirs = vec![root.join("bin")];
        assert!(runnable("nasm -f elf64 a.asm", &root, &dirs));
        assert!(!runnable("nasm a.asm && ld a.o", &root, &dirs));
        assert!(runnable("./gradlew build", &root, &dirs));
        assert!(!runnable("shellcheck *.sh", &root, &dirs));
        let names = missing(
            &["shellcheck *.sh".into(), "ld a".into(), "nasm x".into()],
            &root,
            &dirs,
        );
        assert_eq!(names, ["ld", "shellcheck"]);
        std::fs::remove_dir_all(root).expect("уборка");
    }
}

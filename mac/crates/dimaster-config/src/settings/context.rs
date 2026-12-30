//! Контекст запуска, который Lua видит в глобальной таблице `dimaster`.

use std::path::Path;

use dimaster_i18n::tr;

use mlua::{Lua, Table};

// имя становится частью пути модуля, поэтому допускаются только простые символы
fn slug(text: &str) -> String {
    text.trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect()
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// Возвращает каноническое имя текущей операционной системы для Lua и конфига.
///
/// Гарантирует стабильные значения `"macos"` и `"linux"` в `dimaster.os`,
/// чтобы пользовательские сценарии не зависели от деталей `std::env::consts::OS`.
pub fn os_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        std::env::consts::OS
    }
}

fn build(lua: &Lua, directory: &Path) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    table.set("os", os_name())?;
    let hostname = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    table.set("hostname", slug(&hostname))?;
    // "ubuntu:GNOME" -> "gnome"
    let desktop = env("XDG_CURRENT_DESKTOP");
    table.set(
        "desktop",
        slug(desktop.rsplit(':').next().unwrap_or_default()),
    )?;
    table.set("session", slug(&env("XDG_SESSION_TYPE")))?;
    table.set("ssh", !env("SSH_CONNECTION").is_empty())?;
    table.set("profile", slug(&env("DIMASTER_PROFILE")))?;
    table.set("config_dir", directory.to_string_lossy().into_owned())?;
    let translate = lua.create_function(|_, text: String| Ok(tr(&text)))?;
    table.set("tr", translate)?;
    Ok(table)
}

/// Открывает конфигу `require` из его каталога и сообщает контекст.
pub(crate) fn install(lua: &Lua, directory: &Path) -> mlua::Result<()> {
    let package: Table = lua.globals().get("package")?;
    let root = directory.to_string_lossy();
    // только каталог настроек: системные модули и нативные библиотеки Lua здесь не нужны
    package.set("path", format!("{root}/?.lua;{root}/?/init.lua"))?;
    package.set("cpath", "")?;
    lua.globals().set("dimaster", build(lua, directory)?)
}

/// Защищает одноразовый разбор Lua от зависания и бесконечного цикла.
pub(crate) fn guard_lua(lua: &Lua, ms: u64) -> mlua::Result<()> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    let triggers = mlua::HookTriggers {
        every_nth_instruction: Some(10_000),
        ..mlua::HookTriggers::default()
    };
    lua.set_global_hook(triggers, move |_, _| {
        if std::time::Instant::now() > deadline {
            return Err(mlua::Error::runtime(tr(
                "сценарий выполняется слишком долго",
            )));
        }
        Ok(mlua::VmState::Continue)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_name_matches_target_platform() {
        #[cfg(target_os = "linux")]
        assert_eq!(os_name(), "linux");
        #[cfg(target_os = "macos")]
        assert_eq!(os_name(), "macos");
        assert!(!os_name().is_empty());
    }

    #[test]
    fn dimaster_table_exposes_os() {
        let lua = Lua::new();
        install(&lua, Path::new("/tmp")).expect("install context");
        let os: String = lua.load("return dimaster.os").eval().expect("read os");
        assert_eq!(os, os_name());
    }
}

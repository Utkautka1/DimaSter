//! Lua-хуки для встроенных CLI-утилит (`list`, `show`, `find`, `search`, `tree`, `trash`).
//!
//! Читает `~/.config/dimaster/tools.lua`. Файл опциональный: без него
//! утилиты работают без накладных расходов.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use mlua::{Function, HookTriggers, Lua, Table, Value, VmState};

use crate::{config_dir, context};

/// Результат хука `list_entry` в `dimaster list`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ListEntryHook {
    /// Необязательная переопределённая подпись записи.
    pub label: Option<String>,
    /// Необязательный стиль оформления записи.
    pub style: Option<String>,
    /// Скрыть ли запись из вывода.
    pub skip: bool,
}

/// Загруженный сценарий `tools.lua`.
pub struct ToolsLua {
    lua: Lua,
    hooks: Table,
    deadline: Rc<Cell<Instant>>,
}

impl ToolsLua {
    /// Пытается загрузить `tools.lua` из стандартного каталога настроек.
    pub fn load_default() -> Option<Self> {
        let dir = config_dir()?;
        Self::load(&dir)
    }

    /// Загружает `tools.lua` из указанного каталога настроек.
    pub fn load(directory: &Path) -> Option<Self> {
        let path = crate::resolve_config_file(directory, "tools/tools.lua", "tools.lua")?;
        let source = std::fs::read_to_string(path).ok()?;
        match Self::from_source(&source, Some(directory)) {
            Ok(t) => Some(t),
            Err(e) => {
                log::warn!("tools.lua: {e}");
                None
            }
        }
    }

    /// Разбирает и исполняет исходный код `tools.lua`.
    pub fn from_source(source: &str, directory: Option<&Path>) -> mlua::Result<Self> {
        let lua = Lua::new();
        let deadline = Rc::new(Cell::new(
            Instant::now() + std::time::Duration::from_millis(500),
        ));
        install_limit(&lua, deadline.clone())?;
        if let Some(dir) = directory {
            context::install(&lua, dir)?;
        }
        let hooks: Table = lua.load(source).set_name("tools.lua").eval()?;
        Ok(Self {
            lua,
            hooks,
            deadline,
        })
    }

    fn refresh(&self) {
        self.deadline
            .set(Instant::now() + std::time::Duration::from_millis(25));
    }

    /// Хук оформления или скрытия файла в `dimaster list`.
    pub fn list_entry(&self, name: &str, kind: &str, size: u64, ext: &str) -> ListEntryHook {
        let Ok(func) = self.hooks.get::<Function>("list_entry") else {
            return ListEntryHook::default();
        };
        self.refresh();
        let Ok(t) = self.lua.create_table() else {
            return ListEntryHook::default();
        };
        let _ = (
            t.set("name", name),
            t.set("kind", kind),
            t.set("size", size),
            t.set("ext", ext),
        );
        let Ok(Value::Table(res)) = func.call::<Value>(t) else {
            return ListEntryHook::default();
        };
        ListEntryHook {
            label: res.get::<Option<String>>("label").ok().flatten(),
            style: res.get::<Option<String>>("style").ok().flatten(),
            skip: res
                .get::<Option<bool>>("skip")
                .ok()
                .flatten()
                .unwrap_or(false),
        }
    }

    /// Хук обработки строки файла в `dimaster show`.
    pub fn show_line(&self, path: &str, ext: &str, line_no: usize, text: &str) -> Option<String> {
        let func: Function = self.hooks.get("show_line").ok()?;
        self.refresh();
        func.call::<Option<String>>((path, ext, line_no + 1, text))
            .ok()
            .flatten()
    }

    /// Хук фильтрации путей при обходе `find` / `search` / `tree`.
    pub fn explore_skip(&self, path: &str, is_dir: bool) -> bool {
        let Ok(func) = self.hooks.get::<Function>("explore_skip") else {
            return false;
        };
        self.refresh();
        func.call::<Option<bool>>((path, is_dir))
            .ok()
            .flatten()
            .unwrap_or(false)
    }

    /// Проверка разрешения перед перемещением файла в корзину `dimaster trash`.
    pub fn trash_allow(&self, path: &str) -> Result<(), String> {
        let Ok(func) = self.hooks.get::<Function>("trash_allow") else {
            return Ok(());
        };
        self.refresh();
        match func.call::<Value>(path) {
            Ok(Value::Boolean(false)) => Err(format!("tools.lua: blocked {path}")),
            Ok(Value::String(msg)) => Err(msg
                .to_str()
                .map_or_else(|_| "blocked".into(), |s| s.to_owned())),
            _ => Ok(()),
        }
    }
}

fn install_limit(lua: &Lua, deadline: Rc<Cell<Instant>>) -> mlua::Result<()> {
    let triggers = HookTriggers {
        every_nth_instruction: Some(10_000),
        ..HookTriggers::default()
    };
    lua.set_global_hook(triggers, move |_, _| {
        if Instant::now() > deadline.get() {
            return Err(mlua::Error::runtime("tools.lua timeout"));
        }
        Ok(VmState::Continue)
    })
}

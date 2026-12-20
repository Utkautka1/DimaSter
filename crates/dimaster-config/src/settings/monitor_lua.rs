//! Расширение монитора процессов `dimaster top` через `~/.config/dimaster/top.lua`.
//!
//! Скрипт может вернуть таблицу с функциями `columns`, `filter`, `format`,
//! `row_style` и `on_key`. Ошибка скрипта или таймаут не роняют интерфейс.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use mlua::{Function, HookTriggers, Lua, Table, Value, VmState};

use crate::context;

/// Сведения о процессе, передаваемые в хуки `top.lua`.
#[derive(Debug, Clone)]
pub struct TopProcessInfo<'a> {
    /// Идентификатор процесса (PID).
    pub pid: i32,
    /// Идентификатор родительского процесса (PPID).
    pub parent: i32,
    /// Имя владельца процесса.
    pub user: &'a str,
    /// Значение приоритета `nice`.
    pub nice: i64,
    /// Число потоков процесса.
    pub threads: u64,
    /// Потребление оперативной памяти (RSS) в байтах.
    pub memory: u64,
    /// Загрузка CPU в процентах.
    pub cpu: f64,
    /// Доля используемой памяти в процентах.
    pub mem: f64,
    /// Однобуквенный код состояния процесса.
    pub state: char,
    /// Командная строка запуска процесса.
    pub command: &'a str,
}

/// Загруженный сценарий `top.lua`.
pub struct TopLua {
    lua: Lua,
    hooks: Table,
    deadline: Rc<Cell<Instant>>,
}

impl TopLua {
    /// Загружает `tools/top.lua` или `top.lua` из каталога настроек.
    pub fn load(directory: &Path) -> Option<Self> {
        let path = crate::resolve_config_file(directory, "tools/top.lua", "top.lua")?;
        let source = std::fs::read_to_string(&path).ok()?;
        match Self::from_source(&source, Some(directory)) {
            Ok(top) => Some(top),
            Err(e) => {
                log::warn!("top.lua: {e}");
                None
            }
        }
    }

    /// Разбирает и исполняет исходный код `top.lua`.
    pub fn from_source(source: &str, directory: Option<&Path>) -> mlua::Result<Self> {
        let lua = Lua::new();
        let deadline = Rc::new(Cell::new(
            Instant::now() + dimaster_limits::PLUGIN_BUDGET_MS.millis(),
        ));
        install_limit(&lua, deadline.clone())?;
        if let Some(dir) = directory {
            context::install(&lua, dir)?;
        }
        let hooks: Table = lua.load(source).set_name("top.lua").eval()?;
        Ok(Self {
            lua,
            hooks,
            deadline,
        })
    }

    fn refresh_budget(&self, ms: u64) {
        self.deadline
            .set(Instant::now() + std::time::Duration::from_millis(ms));
    }

    /// Переопределяет или дополняет список колонок таблицы.
    pub fn columns(&self, current: &[String]) -> Option<Vec<String>> {
        self.refresh_budget(200);
        if let Ok(list) = self.hooks.get::<Vec<String>>("columns") {
            return Some(list);
        }
        let func: Function = self.hooks.get("columns").ok()?;
        let input = self
            .lua
            .create_sequence_from(current.iter().map(String::as_str))
            .ok()?;
        func.call::<Option<Vec<String>>>(input).ok().flatten()
    }

    /// Возвращает `false`, если процесс нужно скрыть.
    pub fn filter(&self, info: &TopProcessInfo<'_>) -> bool {
        let Ok(func) = self.hooks.get::<Function>("filter") else {
            return true;
        };
        self.refresh_budget(5);
        proc_table(&self.lua, info)
            .and_then(|t| func.call::<Value>(t))
            .map(|v| !matches!(v, Value::Boolean(false)))
            .unwrap_or(true)
    }

    /// Переопределяет текст ячейки в таблице процессов.
    pub fn format(&self, info: &TopProcessInfo<'_>, col: &str, value: &str) -> Option<String> {
        let func: Function = self.hooks.get("format").ok()?;
        self.refresh_budget(5);
        let t = proc_table(&self.lua, info).ok()?;
        func.call::<Option<String>>((t, col, value)).ok().flatten()
    }

    /// Возвращает SGR-код стиля всей строки (например `"1;31"`).
    pub fn row_style(&self, info: &TopProcessInfo<'_>) -> Option<String> {
        let func: Function = self.hooks.get("row_style").ok()?;
        self.refresh_budget(5);
        let t = proc_table(&self.lua, info).ok()?;
        func.call::<Option<String>>(t)
            .ok()
            .flatten()
            .filter(|s| !s.is_empty())
    }

    /// Обработка клавиши из `top.lua`: возвращает действие или сообщение `message:...`.
    pub fn on_key(&self, key: &str, info: Option<&TopProcessInfo<'_>>) -> Option<String> {
        let func: Function = self.hooks.get("on_key").ok()?;
        self.refresh_budget(100);
        let arg = info
            .and_then(|i| proc_table(&self.lua, i).ok())
            .map_or(Value::Nil, Value::Table);
        func.call::<Option<String>>((key, arg))
            .ok()
            .flatten()
            .filter(|s| !s.is_empty())
    }
}

fn proc_table(lua: &Lua, p: &TopProcessInfo<'_>) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("pid", p.pid)?;
    t.set("parent", p.parent)?;
    t.set("user", p.user)?;
    t.set("nice", p.nice)?;
    t.set("threads", p.threads)?;
    t.set("memory", p.memory)?;
    t.set("cpu", p.cpu)?;
    t.set("mem", p.mem)?;
    t.set("state", p.state.to_string())?;
    t.set("command", p.command)?;
    Ok(t)
}

fn install_limit(lua: &Lua, deadline: Rc<Cell<Instant>>) -> mlua::Result<()> {
    let triggers = HookTriggers {
        every_nth_instruction: Some(10_000),
        ..HookTriggers::default()
    };
    lua.set_global_hook(triggers, move |_, _| {
        if Instant::now() > deadline.get() {
            return Err(mlua::Error::runtime("top.lua timeout"));
        }
        Ok(VmState::Continue)
    })
}

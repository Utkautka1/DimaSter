//! Плагины самого терминала: `plugins/*.lua` в каталоге настроек.
//!
//! Плагин не получает доступ к внутренностям: он читает снимок состояния и
//! складывает желаемые действия в очередь, которую выполняет приложение.
//! Зависший плагин прерывается по времени, чтобы не заморозить окно.

mod api;
mod draw;
mod effects;
mod hooks;
mod snapshot;
mod status;

use dimaster_i18n::t;
use dimaster_i18n::tr;
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use mlua::{Function, HookTriggers, Lua, Table, VmState};

use crate::context;

pub use draw::{Paint, Shape};
pub use effects::{
    CellPatch, Effect, InputDecision, KeyDecision, KeyHookEvent, OutputRule, PickItem,
    SpawnRequest, SpawnResult,
};
pub use snapshot::{CellSnapshot, CursorInfo, GridSize, RowSnapshot, Snapshot, ThemeSnapshot};
pub use status::{BarStyle, Segment, StatusBar, StatusLine};

#[derive(Default)]
struct Shared {
    snapshot: RefCell<Snapshot>,
    effects: RefCell<Vec<Effect>>,
}

/// Загруженные плагины.
pub struct Plugins {
    registry: Table,
    shared: Rc<Shared>,
    deadline: Rc<Cell<Instant>>,
    pub(crate) hot_key_enabled: Cell<bool>,
    pub(crate) hot_input_enabled: Cell<bool>,
    pub(crate) hot_cells_enabled: Cell<bool>,
    // интерпретатор должен жить, пока жив реестр
    lua: Lua,
    directory: std::path::PathBuf,
}

fn limit_time(lua: &Lua, deadline: Rc<Cell<Instant>>) -> mlua::Result<()> {
    let triggers = HookTriggers {
        every_nth_instruction: Some(10_000),
        ..HookTriggers::default()
    };
    lua.set_global_hook(triggers, move |_, _| {
        if Instant::now() > deadline.get() {
            return Err(mlua::Error::runtime(tr("плагин выполняется слишком долго")));
        }
        Ok(VmState::Continue)
    })
}

fn scripts(directory: &Path) -> Vec<std::path::PathBuf> {
    let entries = std::fs::read_dir(directory.join("plugins"))
        .into_iter()
        .flatten()
        .flatten();
    let mut found: Vec<_> = entries
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "lua"))
        .collect();
    found.sort();
    found
}

// у каждого файла свой запас времени; сломанный не мешает остальным
// до какого момента может работать следующий вызов Lua
fn allowance() -> Instant {
    Instant::now() + dimaster_limits::PLUGIN_BUDGET_MS.millis()
}

fn run_scripts(lua: &Lua, directory: &Path, deadline: &Cell<Instant>) -> Vec<String> {
    let mut errors = Vec::new();
    for path in scripts(directory) {
        deadline.set(allowance());
        let name = path.display().to_string();
        let result = std::fs::read_to_string(&path)
            .map_err(mlua::Error::external)
            .and_then(|source| lua.load(source).set_name(name.as_str()).exec());
        errors.extend(result.err().map(|e| format!("{name}: {e}")));
    }
    errors
}

// пользовательский ui/statusbar.lua (или statusbar.lua) либо встроенный
fn run_statusbar(lua: &Lua, directory: &Path) -> Result<(), String> {
    let path = crate::resolve_config_file(directory, "ui/statusbar.lua", "statusbar.lua");
    let source = path
        .as_deref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_else(|| include_str!("../scaffold/files/statusbar.lua").to_owned());
    lua.load(source)
        .set_name("statusbar.lua")
        .exec()
        .map_err(|e| format!("statusbar.lua: {e}"))
}

// без файла рисовать нечего
fn run_draw(lua: &Lua, directory: &Path) -> Result<(), String> {
    let Some(path) = crate::resolve_config_file(directory, "ui/draw.lua", "draw.lua") else {
        return Ok(());
    };
    let Ok(source) = std::fs::read_to_string(&path) else {
        return Ok(());
    };
    lua.load(source)
        .set_name("draw.lua")
        .exec()
        .map_err(|e| format!("{}: {e}", path.display()))
}

impl Plugins {
    // таблица `info` для statusbar.lua и draw.lua
    fn info(&self, facts: &[(String, String)]) -> mlua::Result<Table> {
        let info = self.lua.create_table()?;
        for (name, value) in facts {
            info.set(name.as_str(), value.as_str())?;
        }
        Ok(info)
    }

    fn sync_hot_hooks(&self) {
        let (k, i, c) = self.hot_hooks();
        self.hot_key_enabled.set(k);
        self.hot_input_enabled.set(i);
        self.hot_cells_enabled.set(c);
    }

    fn load_scripts(lua: &Lua, directory: &Path, deadline: &Cell<Instant>) -> Vec<String> {
        let mut errors = run_scripts(lua, directory, deadline);
        deadline.set(allowance());
        errors.extend(run_statusbar(lua, directory).err());
        deadline.set(allowance());
        errors.extend(run_draw(lua, directory).err());
        errors
    }

    /// Возвращает плагины и сообщения о тех, что не загрузились.
    pub fn load(directory: &Path) -> mlua::Result<(Self, Vec<String>)> {
        let lua = Lua::new();
        context::install(&lua, directory)?;
        let (shared, deadline) = (Rc::new(Shared::default()), Rc::new(Cell::new(allowance())));
        limit_time(&lua, deadline.clone())?;
        api::install(&lua, &shared)?;
        let registry: Table = lua
            .load(include_str!("prelude.lua"))
            .set_name("prelude")
            .eval()?;
        let errors = Self::load_scripts(&lua, directory, &deadline);
        let _ = shared.effects.take();
        let plugins = Self::from_parts(registry, shared, deadline, lua, directory);
        plugins.sync_hot_hooks();
        Ok((plugins, errors))
    }

    fn from_parts(
        registry: Table,
        shared: Rc<Shared>,
        deadline: Rc<Cell<Instant>>,
        lua: Lua,
        directory: &Path,
    ) -> Self {
        Self {
            registry,
            shared,
            deadline,
            hot_key_enabled: Cell::new(true),
            hot_input_enabled: Cell::new(true),
            hot_cells_enabled: Cell::new(true),
            lua,
            directory: directory.to_path_buf(),
        }
    }

    /// Заменяет строку статуса сценарием; `None` — вернуть `statusbar.lua`.
    pub fn set_bar(&self, source: Option<&str>) -> Result<(), String> {
        self.deadline.set(allowance());
        match source {
            Some(source) => self
                .lua
                .load(source)
                .set_name("style")
                .exec()
                .map_err(|e| e.to_string()),
            None => run_statusbar(&self.lua, &self.directory),
        }
    }

    pub(crate) fn refresh_budget(&self) {
        self.deadline.set(allowance());
    }

    pub(crate) fn refresh_hot_budget(&self) {
        self.deadline
            .set(Instant::now() + dimaster_limits::PLUGIN_HOT_BUDGET_MS.millis());
    }

    // свежий снимок и новый запас времени перед вызовом Lua
    fn prepare_call(&self, snapshot: Snapshot) {
        *self.shared.snapshot.borrow_mut() = snapshot;
        self.refresh_budget();
    }

    pub(crate) fn prepare_hot_call(&self, snapshot: Snapshot) {
        *self.shared.snapshot.borrow_mut() = snapshot;
        self.refresh_hot_budget();
    }

    fn call(&self, method: &str, arguments: impl mlua::IntoLuaMulti, snapshot: Snapshot) {
        self.prepare_call(snapshot);
        let result = self
            .registry
            .get::<Function>(method)
            .and_then(|f| f.call::<()>(arguments));
        if let Err(e) = result {
            log::warn!("{}", t!("Плагины: {error}", error = e));
        }
    }

    /// Сообщает о событии: `startup`, `title`, `cwd`, `focus`, `notification`.
    pub fn emit(&self, event: &str, value: &str, snapshot: Snapshot) -> Vec<Effect> {
        self.call("emit", (event, value), snapshot);
        self.shared.effects.take()
    }

    /// Запускает зарегистрированную команду плагина по имени.
    pub fn run(&self, command: &str, snapshot: Snapshot) -> Vec<Effect> {
        self.call("run", command, snapshot);
        self.shared.effects.take()
    }

    /// Проверяет, зарегистрирована ли команда плагина через `dimaster.command`.
    pub fn has_command(&self, name: &str) -> bool {
        self.refresh_budget();
        self.registry
            .get::<Function>("has_command")
            .and_then(|f| f.call::<bool>(name))
            .unwrap_or(false)
    }

    /// Исполняет произвольный фрагмент Lua из `dimaster ctl lua` в песочнице плагинов.
    pub fn eval(
        &self,
        code: &str,
        snapshot: Snapshot,
    ) -> Result<(Option<String>, Vec<Effect>), String> {
        self.prepare_call(snapshot);
        let value = self
            .lua
            .load(code)
            .set_name("ctl")
            .eval::<mlua::Value>()
            .map_err(|e| e.to_string())?;
        let text = match value {
            mlua::Value::Nil => None,
            mlua::Value::String(s) => Some(s.to_str().map(|t| t.to_owned()).unwrap_or_default()),
            mlua::Value::Boolean(b) => Some(b.to_string()),
            mlua::Value::Integer(i) => Some(i.to_string()),
            mlua::Value::Number(n) => Some(n.to_string()),
            other => Some(format!("{other:?}")),
        };
        Ok((text, self.shared.effects.take()))
    }

    /// Команды плагинов: имя и название для палитры.
    pub fn commands(&self) -> Vec<(String, String)> {
        self.refresh_budget();
        let list = self
            .registry
            .get::<Function>("list")
            .and_then(|f| f.call::<Vec<Vec<String>>>(()));
        list.unwrap_or_default()
            .into_iter()
            .filter_map(|pair| Some((pair.first()?.clone(), pair.get(1)?.clone())))
            .collect()
    }
}

//! Клавиши, таймеры, события, диалоги и горячие хуки ввода/вывода/ячеек.

use mlua::{Function, IntoLua, Lua, Table, Value};

use super::effects::{
    CellPatch, InputDecision, KeyDecision, KeyHookEvent, SpawnResult, parse_cell_patches,
};
use super::{Effect, Plugins, Snapshot};
use crate::Chord;

fn key_event_table(lua: &Lua, event: &KeyHookEvent) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("key", event.key.as_str())?;
    t.set("text", event.text.as_deref())?;
    t.set("chord", event.chord.as_str())?;
    t.set("shift", event.shift)?;
    t.set("ctrl", event.ctrl)?;
    t.set("alt", event.alt)?;
    t.set("super_key", event.super_key)?;
    t.set("repeat_key", event.repeat)?;
    Ok(t)
}

fn parse_key_decision(val: Value) -> KeyDecision {
    match val {
        Value::Boolean(true) => KeyDecision::Consume,
        Value::Table(t) => {
            if let Ok(Some(send)) = t.get::<Option<String>>("send") {
                return KeyDecision::Send(send);
            }
            if let Ok(Some(action)) = t.get::<Option<String>>("action") {
                return KeyDecision::Action(action);
            }
            match t.get::<Option<bool>>("consume").ok().flatten() {
                Some(false) => KeyDecision::Pass,
                _ => KeyDecision::Consume,
            }
        }
        _ => KeyDecision::Pass,
    }
}

fn parse_input_decision(val: Value) -> InputDecision {
    match val {
        Value::Boolean(false) => InputDecision::Cancel,
        Value::String(s) => match s.to_str() {
            Ok(text) => InputDecision::Replace(text.to_owned()),
            Err(_) => InputDecision::Pass,
        },
        _ => InputDecision::Pass,
    }
}

impl Plugins {
    /// Нажатия, привязанные через `dimaster.bind`, в порядке регистрации.
    pub fn keys(&self) -> Vec<Chord> {
        self.refresh_budget();
        let list = self
            .registry
            .get::<Function>("keys")
            .and_then(|f| f.call::<Vec<String>>(()));
        let parse = |text: &String| {
            Chord::parse(text).unwrap_or_else(|| Chord::new("", Default::default()))
        };
        list.unwrap_or_default().iter().map(parse).collect()
    }

    /// Нажатие номер `index`; `false` — обработчик отдал клавишу дальше.
    pub fn key(&self, index: usize, snapshot: Snapshot) -> (bool, Vec<Effect>) {
        self.prepare_call(snapshot);
        let consumed = self
            .registry
            .get::<Function>("key")
            .and_then(|f| f.call::<bool>(index + 1));
        let consumed = consumed.unwrap_or_else(|e| {
            log::warn!("bind: {e}");
            false
        });
        (consumed, self.shared.effects.take())
    }

    /// Периоды таймеров `dimaster.every` в секундах.
    pub fn timers(&self) -> Vec<f64> {
        self.refresh_budget();
        self.registry
            .get::<Function>("intervals")
            .and_then(|f| f.call::<Vec<f64>>(()))
            .unwrap_or_default()
    }

    /// Вызывает обработчик таймера `dimaster.every` с указанным индексом.
    pub fn tick(&self, index: usize, snapshot: Snapshot) -> Vec<Effect> {
        self.call("tick", index + 1, snapshot);
        self.shared.effects.take()
    }

    /// Событие `command`: текст, код завершения и длительность в секундах.
    pub fn command_finished(
        &self,
        command: &str,
        exit: i32,
        seconds: f64,
        snapshot: Snapshot,
    ) -> Vec<Effect> {
        self.call("emit", ("command", command, exit, seconds), snapshot);
        self.shared.effects.take()
    }

    /// Разрешает зарегистрированный callback (`pick`, `prompt`, `confirm`, `on_click`).
    pub fn resolve_callback(
        &self,
        id: u64,
        arg1: Option<&str>,
        arg2: Option<&str>,
        snapshot: Snapshot,
    ) -> Vec<Effect> {
        self.call("resolve", (id, arg1, arg2), snapshot);
        self.shared.effects.take()
    }

    /// Завершает callback подтверждения `confirm` с булевым результатом.
    pub fn resolve_confirm(&self, id: u64, ok: bool, snapshot: Snapshot) -> Vec<Effect> {
        self.call("resolve", (id, ok), snapshot);
        self.shared.effects.take()
    }

    /// Передаёт результат фонового процесса в callback `dimaster.spawn`.
    pub fn resolve_spawn(&self, id: u64, res: &SpawnResult, snapshot: Snapshot) -> Vec<Effect> {
        let Ok(tbl) = self.lua.create_table() else {
            return Vec::new();
        };
        let _ = tbl.set("ok", res.ok);
        let _ = tbl.set("code", res.code);
        let _ = tbl.set("stdout", res.stdout.as_str());
        let _ = tbl.set("stderr", res.stderr.as_str());
        let _ = tbl.set("timed_out", res.timed_out);
        self.call("resolve_spawn", (id, tbl), snapshot);
        self.shared.effects.take()
    }

    /// Какие горячие хуки зарегистрированы: `(on_key, on_input, on_cells)`.
    pub fn hot_hooks(&self) -> (bool, bool, bool) {
        self.refresh_hot_budget();
        let flags = self
            .registry
            .get::<Function>("has_hot_hooks")
            .and_then(|f| f.call::<Vec<bool>>(()))
            .unwrap_or_default();
        (
            flags.first().copied().unwrap_or(false),
            flags.get(1).copied().unwrap_or(false),
            flags.get(2).copied().unwrap_or(false),
        )
    }

    /// Синхронный перехват клавиши на потоке окна с жёстким лимитом времени.
    pub fn key_event(
        &self,
        event: &KeyHookEvent,
        snapshot: Snapshot,
    ) -> (KeyDecision, Vec<Effect>) {
        if !self.hot_key_enabled.get() {
            return (KeyDecision::Pass, Vec::new());
        }
        self.prepare_hot_call(snapshot);
        let result = key_event_table(&self.lua, event)
            .and_then(|t| self.registry.get::<Function>("key_event")?.call::<Value>(t));
        let decision = match result {
            Ok(v) => parse_key_decision(v),
            Err(e) => {
                self.hot_key_enabled.set(false);
                log::warn!("on_key disabled: {e}");
                KeyDecision::Pass
            }
        };
        (decision, self.shared.effects.take())
    }

    /// Синхронный перехват текстового ввода/вставки перед отправкой в PTY.
    pub fn input_text(
        &self,
        text: &str,
        source: &str,
        snapshot: Snapshot,
    ) -> (InputDecision, Vec<Effect>) {
        if !self.hot_input_enabled.get() {
            return (InputDecision::Pass, Vec::new());
        }
        self.prepare_hot_call(snapshot);
        let result = self
            .registry
            .get::<Function>("input_text")
            .and_then(|f| f.call::<Value>((text, source)));
        let decision = match result {
            Ok(v) => parse_input_decision(v),
            Err(e) => {
                self.hot_input_enabled.set(false);
                log::warn!("on_input disabled: {e}");
                InputDecision::Pass
            }
        };
        (decision, self.shared.effects.take())
    }

    /// Батч-оверлей ячеек для видимых/изменившихся строк при сборке кадра.
    pub fn cell_patches(&self, dirty_rows: &[usize], snapshot: Snapshot) -> Vec<CellPatch> {
        if !self.hot_cells_enabled.get() {
            return Vec::new();
        }
        let info = match self.cell_info(&snapshot, dirty_rows) {
            Ok(info) => info,
            Err(_) => return Vec::new(),
        };
        self.prepare_hot_call(snapshot);
        let result = self
            .registry
            .get::<Function>("cell_patches")
            .and_then(|f| f.call::<Option<Table>>(info));
        match result {
            Ok(Some(t)) => parse_cell_patches(&t),
            Ok(None) => Vec::new(),
            Err(e) => {
                self.hot_cells_enabled.set(false);
                log::warn!("on_cells disabled: {e}");
                Vec::new()
            }
        }
    }

    fn cell_info(&self, snapshot: &Snapshot, dirty_rows: &[usize]) -> mlua::Result<Value> {
        let t = self.lua.create_table()?;
        t.set("rows", snapshot.size.rows)?;
        t.set("cols", snapshot.size.cols)?;
        let list = self.lua.create_table()?;
        for (idx, row) in dirty_rows.iter().enumerate() {
            list.set(idx + 1, row + 1)?;
        }
        t.set("dirty_rows", list)?;
        t.into_lua(&self.lua)
    }
}

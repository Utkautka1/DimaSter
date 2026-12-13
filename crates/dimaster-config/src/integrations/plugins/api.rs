//! Функции таблицы `dimaster`, реализованные на стороне Rust.
//!
//! Разделено на эффекты (ставятся в очередь), скалярные чтения снимка и
//! доступ к ячейкам/строкам видимой сетки.

use dimaster_i18n::t;
use std::rc::Rc;

use mlua::{Lua, Table, Value};

use super::effects::{parse_output_rules, parse_pick_items, parse_spawn_request};
use super::snapshot::CellSnapshot;
use super::{Effect, Shared, Snapshot};

fn push(shared: &Shared, effect: Effect) {
    let mut effects = shared.effects.borrow_mut();
    if effects.len() < dimaster_limits::PLUGIN_EFFECTS.size() {
        effects.push(effect);
    }
}

fn queue<A: mlua::FromLuaMulti + 'static>(
    lua: &Lua,
    api: &Table,
    shared: &Rc<Shared>,
    name: &str,
    effect: impl Fn(A) -> Effect + 'static,
) -> mlua::Result<()> {
    let shared = shared.clone();
    let function = move |_: &Lua, arguments: A| {
        push(&shared, effect(arguments));
        Ok(())
    };
    api.set(name, lua.create_function(function)?)
}

fn basic_effects(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    queue(lua, api, shared, "send", Effect::Send)?;
    queue(lua, api, shared, "action", Effect::Action)?;
    queue(lua, api, shared, "set_literal", Effect::Set)?;
    queue(lua, api, shared, "reset", |(): ()| Effect::Reset)?;
    queue(lua, api, shared, "notify", |(title, body)| Effect::Notify {
        title,
        body,
    })
}

fn ui_effects(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    queue(lua, api, shared, "copy", Effect::Copy)?;
    queue(lua, api, shared, "scroll_by", Effect::Scroll)?;
    queue(lua, api, shared, "notice", Effect::Notice)?;
    queue(lua, api, shared, "set_skin", Effect::Skin)?;
    queue(lua, api, shared, "set_style", Effect::Style)?;
    queue(lua, api, shared, "close", |(): ()| Effect::CloseWindow)?;
    let s = shared.clone();
    api.set(
        "open_window",
        lua.create_function(move |_, opts: Option<Table>| {
            let directory = opts
                .as_ref()
                .and_then(|t| t.get::<Option<String>>("cwd").ok().flatten());
            let command = opts
                .as_ref()
                .and_then(|t| t.get::<Option<String>>("command").ok().flatten());
            push(&s, Effect::NewWindow { directory, command });
            Ok(())
        })?,
    )
}

fn dialog_effects(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    queue(
        lua,
        api,
        shared,
        "__pick",
        |(id, title, items): (u64, String, Table)| Effect::Pick {
            id,
            title,
            items: parse_pick_items(&items),
        },
    )?;
    queue(lua, api, shared, "__prompt", |(id, title, initial)| {
        Effect::Prompt { id, title, initial }
    })?;
    queue(lua, api, shared, "__confirm", |(id, title)| {
        Effect::Confirm { id, title }
    })?;
    queue(lua, api, shared, "output_rules", |rules: Table| {
        Effect::OutputRules(parse_output_rules(&rules))
    })
}

fn spawn_effects(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    queue(
        lua,
        api,
        shared,
        "__spawn",
        |(id, program, opts): (u64, String, Option<Table>)| {
            Effect::Spawn(parse_spawn_request(id, program, opts.as_ref()))
        },
    )?;
    queue(lua, api, shared, "cancel_spawn", Effect::CancelSpawn)
}

type Field = fn(&Snapshot) -> &str;

fn text_queries(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    let fields: [(&str, Field); 11] = [
        ("history", |s| &s.history),
        ("title", |s| &s.title),
        ("cwd", |s| &s.cwd),
        ("selection", |s| &s.selection),
        ("screen_text", |s| &s.screen),
        ("mode", |s| &s.mode),
        ("line", |s| &s.line),
        ("clipboard", |s| &s.clipboard),
        ("skin", |s| &s.theme.skin),
        ("style", |s| &s.theme.style),
        ("cursor_shape", |s| &s.cursor.shape),
    ];
    for (name, field) in fields {
        let source = shared.clone();
        let read = move |_: &Lua, (): ()| Ok(field(&source.snapshot.borrow()).to_owned());
        api.set(name, lua.create_function(read)?)?;
    }
    Ok(())
}

fn snap_fn<R: mlua::IntoLua + 'static>(
    lua: &Lua,
    api: &Table,
    shared: &Rc<Shared>,
    name: &str,
    build: impl Fn(&Lua, &Snapshot) -> mlua::Result<R> + 'static,
) -> mlua::Result<()> {
    let s = shared.clone();
    api.set(
        name,
        lua.create_function(move |lua, ()| build(lua, &s.snapshot.borrow()))?,
    )
}

fn state_queries(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    snap_fn(lua, api, shared, "alternate", |_, s| Ok(s.alternate))?;
    snap_fn(lua, api, shared, "focused", |_, s| Ok(s.focused))?;
    snap_fn(lua, api, shared, "scroll", |_, s| Ok(s.scroll))?;
    snap_fn(lua, api, shared, "cursor", cursor_table)?;
    snap_fn(lua, api, shared, "size", size_table)?;
    snap_fn(lua, api, shared, "theme", theme_table)?;
    snap_fn(lua, api, shared, "env", env_table)
}

fn cursor_table(lua: &Lua, snap: &Snapshot) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("row", snap.cursor.row + 1)?;
    t.set("col", snap.cursor.col + 1)?;
    t.set("visible", snap.cursor.visible)?;
    t.set("shape", snap.cursor.shape.as_str())?;
    Ok(t)
}

fn size_table(lua: &Lua, snap: &Snapshot) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("rows", snap.size.rows)?;
    t.set("cols", snap.size.cols)?;
    t.set("width", snap.size.width)?;
    t.set("height", snap.size.height)?;
    t.set("cell_width", snap.size.cell_width)?;
    t.set("cell_height", snap.size.cell_height)?;
    Ok(t)
}

fn theme_table(lua: &Lua, snap: &Snapshot) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("name", snap.theme.name.as_str())?;
    t.set("foreground", snap.theme.foreground.as_str())?;
    t.set("background", snap.theme.background.as_str())?;
    t.set("cursor", snap.theme.cursor.as_str())?;
    t.set("selection", snap.theme.selection_bg.as_str())?;
    t.set("skin", snap.theme.skin.as_str())?;
    t.set("style", snap.theme.style.as_str())?;
    Ok(t)
}

fn env_table(lua: &Lua, snap: &Snapshot) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    for (k, v) in &snap.env {
        t.set(k.as_str(), v.as_str())?;
    }
    Ok(t)
}

fn cell_table(lua: &Lua, cell: &CellSnapshot) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("ch", cell.ch.as_str())?;
    t.set("fg", cell.fg.as_deref())?;
    t.set("bg", cell.bg.as_deref())?;
    t.set("bold", cell.bold)?;
    t.set("italic", cell.italic)?;
    t.set("underline", cell.underline)?;
    t.set("dim", cell.dim)?;
    t.set("reverse", cell.reverse)?;
    t.set("wide", cell.wide)?;
    Ok(t)
}

fn row_query(lua: &Lua, shared: &Rc<Shared>) -> mlua::Result<mlua::Function> {
    let sr = shared.clone();
    lua.create_function(move |lua, index: usize| {
        let snap = sr.snapshot.borrow();
        let Some(row) = index.checked_sub(1).and_then(|i| snap.rows.get(i)) else {
            return Ok(Value::Nil);
        };
        let t = lua.create_table()?;
        t.set("text", row.text.as_str())?;
        t.set("wrapped", row.wrapped)?;
        Ok(Value::Table(t))
    })
}

fn cell_query(lua: &Lua, shared: &Rc<Shared>) -> mlua::Result<mlua::Function> {
    let sc = shared.clone();
    lua.create_function(move |lua, (r, c): (usize, usize)| {
        let snap = sc.snapshot.borrow();
        let cell = r
            .checked_sub(1)
            .and_then(|ri| snap.rows.get(ri))
            .and_then(|row| c.checked_sub(1).and_then(|ci| row.cells.get(ci)));
        match cell {
            Some(cell) => Ok(Value::Table(cell_table(lua, cell)?)),
            None => Ok(Value::Nil),
        }
    })
}

fn grid_queries(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    api.set("row", row_query(lua, shared)?)?;
    api.set("cell", cell_query(lua, shared)?)
}

pub(super) fn install(lua: &Lua, shared: &Rc<Shared>) -> mlua::Result<()> {
    let api: Table = lua.globals().get("dimaster")?;
    basic_effects(lua, &api, shared)?;
    ui_effects(lua, &api, shared)?;
    dialog_effects(lua, &api, shared)?;
    spawn_effects(lua, &api, shared)?;
    text_queries(lua, &api, shared)?;
    state_queries(lua, &api, shared)?;
    grid_queries(lua, &api, shared)?;
    let log = lua.create_function(|_, message: String| {
        log::warn!("{}", t!("плагин: {message}", message = message));
        Ok(())
    })?;
    api.set("log", log)
}

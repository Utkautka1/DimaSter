//! TUI для контейнеров: `dimaster docker`.
//!
//! Всё делается через клиент `docker` без shell: локально он учитывает текущий
//! context, на сервере вызывается как `docker -H ssh://имя`. Запросы идут в
//! фоновых потоках, поэтому медленный демон не замораживает экран.

mod core;
mod remote;
mod ui;

pub(crate) use core::{actions, kind, logs, process, timing};
pub(crate) use remote::{host, mux, tunnel, worker};
pub(crate) use ui::{app, render, terminal};

pub use app::App;
pub use host::Host;
pub use process::capture;
pub use terminal::run;

//! Разбор управляющих последовательностей и применение команд терминала.

pub(crate) mod charset;
pub(crate) mod command;
pub(crate) mod dispatch;
pub(crate) mod edit;
pub(crate) mod extensions;
pub(crate) mod keyboard;
pub(crate) mod modes;
pub(crate) mod osc;
pub(crate) mod query;
pub(crate) mod report;
pub(crate) mod reset;
pub(crate) mod sgr;
pub(crate) mod untrusted;

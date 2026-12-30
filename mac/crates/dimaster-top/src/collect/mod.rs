//! Сбор метрик системы и процессов из `/proc`, `/sys` (Linux) и `sysctl`/`libproc` (macOS).

#[cfg(target_os = "macos")]
mod macos_ffi;
#[cfg(any(target_os = "macos", test))]
mod macos_parse;
pub(crate) mod process;
pub(crate) mod rows;
pub(crate) mod system;

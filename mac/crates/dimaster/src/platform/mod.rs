//! Платформенный слой окна и цикла событий.
//!
//! Объединяет общие типы (`types`), межпоточный канал пробуждения (`wake`)
//! и нативные бэкенды Linux (Wayland/X11) и macOS (AppKit).

pub(crate) mod types;
pub(crate) mod wake;

pub(crate) use types::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::*;

// Чистые модули macOS-трансляции событий и клавиатуры собираются в тестах
// и на Linux, чтобы регрессионные проверки работали в Linux CI.
#[cfg(all(test, not(target_os = "macos")))]
#[path = "macos/events.rs"]
pub(crate) mod macos_events_test;

#[cfg(all(test, not(target_os = "macos")))]
#[path = "macos/keyboard.rs"]
pub(crate) mod macos_keyboard_test;

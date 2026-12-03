//! Серия сохранений сливается в одно перечитывание: редакторы пишут файл
//! несколькими событиями подряд.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static WAITING: AtomicBool = AtomicBool::new(false);

/// Вызывает `action` через `delay_ms` после первого события серии.
pub(crate) fn fire(delay_ms: u64, action: Arc<dyn Fn() + Send + Sync>) {
    if WAITING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(delay_ms));
        // события после паузы начнут новую серию
        WAITING.store(false, Ordering::SeqCst);
        action();
    });
}

//! Серия сохранений сливается в одно перечитывание: редакторы пишут файл
//! несколькими событиями подряд.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static RUNNING: AtomicBool = AtomicBool::new(false);
static DEADLINE_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Вызывает `action` после затухания серии событий длительностью `delay_ms`.
pub(crate) fn fire(delay_ms: u64, action: Arc<dyn Fn() + Send + Sync>) {
    DEADLINE_MS.store(now_ms().saturating_add(delay_ms), Ordering::SeqCst);
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        loop {
            let left = DEADLINE_MS.load(Ordering::SeqCst).saturating_sub(now_ms());
            if left == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(left.min(200)));
        }
        RUNNING.store(false, Ordering::SeqCst);
        action();
    });
}

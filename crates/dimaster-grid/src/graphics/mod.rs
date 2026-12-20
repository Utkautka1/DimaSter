//! Картинки на экране.
//!
//! Картинка привязана к строке, на которой начинается: так она сама
//! прокручивается вместе с текстом, уходит в историю, переживает reflow и
//! освобождается, когда строка вытесняется.

mod budget;
mod defer;
mod diacritics;
mod fit;
mod iterm;
mod kitty;
mod own;
mod place;
mod sixel;
mod store;

use dimaster_i18n::t;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use dimaster_image::Animation;
use parking_lot::RwLock;

pub(crate) use defer::Then;
pub use defer::{DecodedImage, SlowImage};
pub use diacritics::{PLACEHOLDER_CHAR, PlaceholderCell, placeholder_info};
pub(crate) use kitty::Pending;
pub(crate) use store::Store;

use crate::terminal::State;

/// Состояние воспроизведения анимации Kitty (`a=a`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Playback {
    pub(crate) running: bool,
    pub(crate) paused_frame: usize,
    pub(crate) loops: u32,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            running: true,
            paused_frame: 0,
            loops: 0,
        }
    }
}

/// Декодированная картинка, общая для всех мест, где она показана.
#[derive(Debug)]
pub struct Picture {
    /// Уникальный номер — по нему рендер кэширует текстуры.
    pub serial: u64,
    /// Кадры анимации и её размеры под `RwLock`.
    pub animation: RwLock<Animation>,
    /// Начало отсчёта анимации.
    pub started: RwLock<Instant>,
    pub(crate) generation: AtomicU64,
    pub(crate) playback: RwLock<Playback>,
}

impl Picture {
    /// Создаёт новую картинку с заданным серийным номером и анимацией.
    pub fn new(serial: u64, animation: Animation) -> Self {
        Self {
            serial,
            animation: RwLock::new(animation),
            started: RwLock::new(Instant::now()),
            generation: AtomicU64::new(0),
            playback: RwLock::new(Playback::default()),
        }
    }

    /// Возвращает размеры картинки `(ширина, высота)` в пикселях.
    pub fn dimensions(&self) -> (usize, usize) {
        let anim = self.animation.read();
        (anim.width, anim.height)
    }

    /// Возвращает объём памяти, занимаемый кадрами анимации, в байтах.
    pub fn bytes(&self) -> usize {
        self.animation.read().bytes()
    }

    /// Возвращает номер поколения данных картинки для инвалидации кэша.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    /// Возвращает индекс текущего кадра и задержку до следующего (если анимация идёт).
    pub fn current_frame(&self) -> (usize, Option<Duration>) {
        let playback = *self.playback.read();
        let anim = self.animation.read();
        if !playback.running {
            return (
                playback
                    .paused_frame
                    .min(anim.frames.len().saturating_sub(1)),
                None,
            );
        }
        anim.frame_at_limit(self.started.read().elapsed(), playback.loops)
    }

    /// Передаёт RGBA-пиксели указанного кадра в замыкание `f`.
    pub fn with_frame<R>(&self, frame: usize, f: impl FnOnce(&[u8]) -> R) -> Option<R> {
        let anim = self.animation.read();
        anim.frames.get(frame).map(|fr| f(&fr.pixels))
    }
}

/// Картинка, показанная начиная с колонки строки-якоря.
#[derive(Debug, Clone)]
pub struct Placement {
    /// Начальная колонка размещения в строке-якоре.
    pub col: usize,
    /// Ширина размещения в ячейках терминала.
    pub cols: usize,
    /// Высота размещения в ячейках терминала.
    pub rows: usize,
    /// Общая декодированная картинка.
    pub picture: Arc<Picture>,
    // номера картинки и размещения из протокола; (0, 0) — безымянное
    pub(crate) id: (u32, u32),
    // картинка Kitty остаётся под текстом; Sixel и iTerm текст стирает
    pub(crate) under_text: bool,
    /// Обрезка исходника в пикселях `[x, y, w, h]`.
    pub crop: Option<[u32; 4]>,
}

/// Виртуальное размещение (`U=1`) для Unicode-плейсхолдеров (`U+10EEEE`).
#[derive(Debug, Clone)]
pub struct VirtualPlacement {
    /// Общая декодированная картинка.
    pub picture: Arc<Picture>,
    /// Ширина виртуального размещения в ячейках.
    pub cols: usize,
    /// Высота виртуального размещения в ячейках.
    pub rows: usize,
}

impl State {
    /// APC: `G` — протокол Kitty, `D` — собственный протокол DimaSter.
    pub(crate) fn handle_apc(&mut self, data: &[u8]) {
        match data.split_first() {
            Some((b'G', rest)) => self.kitty(rest),
            Some((b'D', rest)) => self.own_protocol(rest),
            _ => log::debug!("{}", t!("неизвестный APC")),
        }
    }
}

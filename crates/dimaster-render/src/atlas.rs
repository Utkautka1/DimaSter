//! Упаковка глифов в одну текстуру «полками».

use std::collections::HashMap;
use std::sync::OnceLock;

use dimaster_font::{Bitmap, FontSystem, GlyphId};

static ATLAS_SIZE: OnceLock<u32> = OnceLock::new();

/// Задаёт размер атласа глифов до первой инициализации рендерера.
pub fn init_atlas_size(px: u32) {
    let _ = ATLAS_SIZE.set(px.clamp(256, 8192));
}

/// Сторона квадратной текстуры атласа в пикселях. Читается один раз: текстура
/// и раскладка глифов не должны разойтись после перечитывания настроек.
pub(crate) fn atlas_size() -> u32 {
    // 2048 есть у любого адаптера; больше — по желанию пользователя
    *ATLAS_SIZE.get_or_init(|| dimaster_limits::GLYPH_ATLAS_PX.u32())
}

/// Где лежит глиф и как его сдвинуть относительно ячейки.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Slot {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) color: bool,
}

/// Новый растр, который ещё надо залить в текстуру.
pub(crate) struct Upload {
    pub(crate) slot: Slot,
    pub(crate) data: Vec<u8>,
}

/// Распределитель места в атласе.
#[derive(Default)]
pub(crate) struct Atlas {
    slots: HashMap<(GlyphId, u32), Option<Slot>>,
    // позиция следующего глифа и высота текущей полки
    x: u32,
    y: u32,
    shelf: u32,
    pub(crate) uploads: Vec<Upload>,
    /// Место кончилось: кадр нужно собрать заново после очистки.
    pub(crate) full: bool,
    /// Растёт при каждой очистке: старые координаты больше не действуют.
    pub(crate) generation: u64,
}

impl Atlas {
    pub(crate) fn clear(&mut self) {
        let generation = self.generation + 1;
        *self = Self {
            generation,
            ..Self::default()
        };
    }

    pub(crate) fn get(&mut self, fonts: &mut FontSystem, id: GlyphId, cells: u32) -> Option<Slot> {
        let key = (id, cells);
        if let Some(slot) = self.slots.get(&key) {
            return *slot;
        }
        let bitmap = fonts.glyph(id, cells);
        if bitmap.data.is_empty() {
            if self.slots.len() < 16_384 {
                self.slots.insert(key, None);
            }
            return None;
        }
        let slot = self.place(bitmap);
        match slot {
            Some(slot) => {
                self.uploads.push(Upload {
                    slot,
                    data: rgba(bitmap),
                });
                self.slots.insert(key, Some(slot));
            }
            None if self.x > 0 || self.y > 0 => self.full = true,
            None => {}
        }
        slot
    }

    fn place(&mut self, bitmap: &Bitmap) -> Option<Slot> {
        let (width, height) = (bitmap.width as u32, bitmap.height as u32);
        if self.x + width > atlas_size() {
            self.x = 0;
            self.y += self.shelf;
            self.shelf = 0;
        }
        if width > atlas_size() || self.y + height > atlas_size() {
            return None;
        }
        let slot = Slot {
            x: self.x,
            y: self.y,
            width,
            height,
            left: bitmap.left,
            top: bitmap.top,
            color: bitmap.color,
        };
        self.x += width;
        self.shelf = self.shelf.max(height);
        Some(slot)
    }
}

// атлас общий: покрытие обычного глифа становится альфой белого пикселя
fn rgba(bitmap: &Bitmap) -> Vec<u8> {
    if bitmap.color {
        return bitmap.data.clone();
    }
    bitmap
        .data
        .iter()
        .flat_map(|&alpha| [255, 255, 255, alpha])
        .collect()
}

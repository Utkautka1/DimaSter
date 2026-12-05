//! Какие горизонтальные полосы кадра изменились.
//!
//! Каждая полоса описывается хэшем всего, что в неё попадает. Буфер окна может
//! отставать на несколько кадров, поэтому хранится короткая история хэшей.

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use crate::frame::Quad;
use crate::scene::Scene;

/// Высота полосы в пикселях: около строки текста.
pub(crate) const BAND: usize = 32;
// старше буферов у оконной системы не бывает
const HISTORY: usize = 4;

/// Хэши полос последних показанных кадров, новые впереди.
#[derive(Default)]
pub(crate) struct Damage(VecDeque<Vec<u64>>);

impl Damage {
    pub(crate) fn forget(&mut self) {
        self.0.clear();
    }

    /// Строки пикселей, которые надо перерисовать в буфере возрастом `age`.
    pub(crate) fn stale(&self, next: &[u64], age: usize, height: usize) -> Vec<Range<usize>> {
        let old = age.checked_sub(1).and_then(|back| self.0.get(back));
        let changed = |band: &usize| old.is_none_or(|old| old.get(*band) != next.get(*band));
        (0..next.len())
            .filter(changed)
            .map(|band| band * BAND..((band + 1) * BAND).min(height))
            .collect()
    }

    pub(crate) fn remember(&mut self, bands: Vec<u64>) {
        self.0.push_front(bands);
        self.0.truncate(HISTORY);
    }
}

fn add(bands: &mut [DefaultHasher], quad: &Quad, extra: impl Hash) {
    let top = quad.position[1];
    let first = (top.max(0.0) as usize) / BAND;
    let last = ((top + quad.size[1]).max(0.0).ceil() as usize).div_ceil(BAND);
    for hasher in bands.iter_mut().take(last).skip(first) {
        bytemuck::bytes_of(quad).hash(hasher);
        extra.hash(hasher);
    }
}

/// Хэш каждой полосы собранного кадра.
pub(crate) fn bands(scene: &Scene, height: usize) -> Vec<u64> {
    let mut bands = vec![DefaultHasher::new(); height.div_ceil(BAND)];
    // после очистки атласа те же координаты означают другой глиф
    for hasher in &mut bands {
        (scene.background, scene.atlas.generation).hash(hasher);
    }
    for quad in &scene.quads {
        add(&mut bands, quad, 0u8);
    }
    for (index, image) in scene.images.quads.iter().enumerate() {
        let picture = &image.picture;
        let layer = index < scene.wallpaper;
        let key = (picture.serial, picture.generation(), image.frame, layer);
        add(&mut bands, &image.quad, key);
    }
    for quad in &scene.overlay {
        add(&mut bands, quad, 1u8);
    }
    bands.iter().map(Hasher::finish).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(second_line: u32) -> Scene {
        let quads = vec![
            Quad::solid([0.0, 0.0], [8.0, 8.0], 1),
            Quad::solid([0.0, 40.0], [8.0, 8.0], second_line),
        ];
        Scene {
            quads,
            ..Scene::default()
        }
    }

    #[test]
    fn only_changed_band_is_stale() {
        let mut damage = Damage::default();
        damage.remember(bands(&scene(2), 96));
        let next = bands(&scene(3), 96);
        assert_eq!(damage.stale(&next, 1, 96), vec![32..64]);
    }

    #[test]
    fn unknown_buffer_is_redrawn_whole() {
        let damage = Damage::default();
        let next = bands(&scene(2), 70);
        assert_eq!(damage.stale(&next, 0, 70), vec![0..32, 32..64, 64..70]);
        assert_eq!(damage.stale(&next, 2, 70).len(), 3);
    }
}

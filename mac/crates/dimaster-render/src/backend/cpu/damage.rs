//! Что в кадре изменилось и что можно просто сдвинуть.
//!
//! Кадр делится на полосы по строкам текста. Хэш полосы считается по
//! координатам относительно её верха, поэтому уехавшая при прокрутке строка
//! узнаётся на новом месте и копируется, а не рисуется заново. Буфер окна может
//! отставать на несколько кадров — хранится короткая история.

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use crate::scene::Scene;
use crate::scene::frame::Quad;

/// Полоса пикселей и хэш всего, что в неё попадает.
#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    pub lines: Range<usize>,
    hash: u64,
}

impl Band {
    pub fn new(lines: Range<usize>, hash: u64) -> Self {
        Self { lines, hash }
    }
}

/// Сначала копии по порядку, затем рисование.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// Откуда (первая строка) и куда.
    pub copies: Vec<(usize, Range<usize>)>,
    pub paint: Vec<Range<usize>>,
}

/// Полосы последних показанных кадров, новые впереди.
#[derive(Default)]
pub struct Damage(VecDeque<Vec<Band>>);

fn same(a: &Band, b: &Band) -> bool {
    a.hash == b.hash && a.lines.len() == b.lines.len()
}

// на сколько полос уехало содержимое: сдвиг с наибольшим числом совпадений
fn shift(old: &[Band], next: &[Band]) -> isize {
    let matches = |by: &isize| {
        let moved = |(i, band): (usize, &Band)| {
            let from = i.checked_add_signed(*by).and_then(|j| old.get(j));
            from.is_some_and(|from| same(from, band)) && !same(&old[i], band)
        };
        next.iter()
            .enumerate()
            .take(old.len())
            .filter(|&b| moved(b))
            .count()
    };
    let limit = next.len() as isize;
    (1..limit)
        .flat_map(|n| [n, -n])
        .filter(|by| matches(by) > 0)
        .max_by_key(matches)
        .unwrap_or(0)
}

fn plan(old: &[Band], next: &[Band]) -> Plan {
    let by = shift(old, next);
    let mut plan = Plan::default();
    for (i, band) in next.iter().enumerate() {
        if old.get(i).is_some_and(|old| old == band) {
            continue;
        }
        let from = i.checked_add_signed(by).and_then(|j| old.get(j));
        match from.filter(|from| same(from, band)) {
            Some(from) => plan.copies.push((from.lines.start, band.lines.clone())),
            None => plan.paint.push(band.lines.clone()),
        }
    }
    // при сдвиге вниз идём с конца, чтобы не затереть ещё не прочитанное
    if by < 0 {
        plan.copies.reverse();
    }
    plan
}

impl Damage {
    pub(crate) fn forget(&mut self) {
        self.0.clear();
    }

    /// Как получить кадр `next` в буфере возрастом `age`.
    pub fn plan(&self, next: &[Band], age: usize) -> Plan {
        match age.checked_sub(1).and_then(|back| self.0.get(back)) {
            Some(old) if old.len() == next.len() => plan(old, next),
            _ => Plan {
                copies: Vec::new(),
                paint: next.iter().map(|band| band.lines.clone()).collect(),
            },
        }
    }

    pub fn remember(&mut self, bands: Vec<Band>) {
        self.0.push_front(bands);
        // буфер старше истории перерисовывается целиком
        self.0.truncate(dimaster_limits::CPU_FRAME_HISTORY.size());
    }
}

// отступ сверху — отдельная полоса, дальше по строке текста
fn split((origin, step): (usize, usize), height: usize) -> Vec<Range<usize>> {
    let origin = origin.min(height);
    let rows = (origin..height).step_by(step.max(1));
    let head = (origin > 0).then_some(0..origin);
    head.into_iter()
        .chain(rows.map(|top| top..(top + step.max(1)).min(height)))
        .collect()
}

fn add(lines: &[Range<usize>], hashers: &mut [DefaultHasher], quad: &Quad, extra: impl Hash) {
    let (top, bottom) = (quad.position[1], quad.position[1] + quad.size[1]);
    let first = lines.partition_point(|band| band.end as f32 <= top);
    for (band, hasher) in lines.iter().zip(hashers).skip(first) {
        if band.start as f32 >= bottom {
            break;
        }
        let mut local = *quad;
        local.position[1] -= band.start as f32;
        bytemuck::bytes_of(&local).hash(hasher);
        extra.hash(hasher);
    }
}

/// Полосы собранного кадра.
pub(crate) fn bands(scene: &Scene, height: usize) -> Vec<Band> {
    let lines = split(scene.rows, height);
    let mut hashers = vec![DefaultHasher::new(); lines.len()];
    // после очистки атласа те же координаты означают другой глиф
    for hasher in &mut hashers {
        let opacity = scene.look.opacity.to_bits();
        (scene.background, scene.atlas.generation, opacity).hash(hasher);
    }
    for quad in &scene.quads {
        add(&lines, &mut hashers, quad, 0u8);
    }
    for (index, image) in scene.images.quads.iter().enumerate() {
        let picture = &image.picture;
        let layer = index < scene.wallpaper;
        let key = (picture.serial, picture.generation(), image.frame, layer);
        add(&lines, &mut hashers, &image.quad, key);
    }
    for quad in &scene.overlay {
        add(&lines, &mut hashers, quad, 1u8);
    }
    let finished = hashers.iter().map(Hasher::finish);
    lines
        .into_iter()
        .zip(finished)
        .map(|(lines, hash)| Band { lines, hash })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::cpu::raster::{Canvas, Texture};

    // строки по 10 пикселей с отступом 4; цвет строки — её номер в «истории»
    fn scene(colors: &[u32]) -> Scene {
        let row = |(i, &color): (usize, &u32)| {
            // выше своей строки на 2 пикселя, как хвосты букв
            Quad::solid(
                [0.0, 2.0 + 10.0 * i as f32],
                [1.0, 8.0 + (color % 3) as f32],
                color,
            )
        };
        Scene {
            quads: colors.iter().enumerate().map(row).collect(),
            rows: (4, 10),
            ..Scene::default()
        }
    }

    fn draw(pixels: &mut [u32], scene: &Scene, lines: Range<usize>) {
        let atlas = Texture {
            data: &[0; 4],
            width: 1,
            height: 1,
        };
        let mut canvas = Canvas {
            width: 1,
            height: pixels.len(),
            pixels,
            clip: lines,
        };
        canvas.clear(0);
        scene.quads.iter().for_each(|quad| canvas.quad(quad, atlas));
    }

    // обновление старого буфера по плану даёт то же, что полная отрисовка
    fn check(before: &[u32], after: &[u32]) -> Plan {
        let (old, new) = (scene(before), scene(after));
        let (mut pixels, mut full) = (vec![0; 67], vec![0; 67]);
        draw(&mut pixels, &old, 0..67);
        draw(&mut full, &new, 0..67);
        let mut damage = Damage::default();
        damage.remember(bands(&old, 67));
        let plan = damage.plan(&bands(&new, 67), 1);
        for (from, to) in &plan.copies {
            pixels.copy_within(*from..*from + to.len(), to.start);
        }
        for lines in &plan.paint {
            draw(&mut pixels, &new, lines.clone());
        }
        assert_eq!(pixels, full);
        plan
    }

    #[test]
    fn scrolling_up_and_down_copies_rows() {
        let up = check(&[1, 2, 3, 4, 5, 6], &[2, 3, 4, 5, 6, 7]);
        let down = check(&[2, 3, 4, 5, 6, 7], &[1, 2, 3, 4, 5, 6]);
        assert!(up.copies.len() >= 3, "{up:?}");
        assert!(down.copies.len() >= 3, "{down:?}");
    }

    #[test]
    fn single_change_repaints_little() {
        let plan = check(&[1, 2, 3, 4, 5, 6], &[1, 2, 9, 4, 5, 6]);
        assert!(plan.copies.is_empty() && plan.paint.len() <= 2, "{plan:?}");
    }

    #[test]
    fn unknown_buffer_is_painted_whole() {
        let next = bands(&scene(&[1]), 67);
        assert_eq!(Damage::default().plan(&next, 0).paint.len(), next.len());
    }
}

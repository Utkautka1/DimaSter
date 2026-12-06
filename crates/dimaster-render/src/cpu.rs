//! Вывод кадра без видеокарты: атлас в обычной памяти, окно в Wayland через
//! свои буферы с альфа-каналом, в остальных системах окон через softbuffer.
//!
//! Vulkan в этом режиме не инициализируется вовсе, поэтому драйвер и `libLLVM`
//! в процесс не загружаются.

use std::num::NonZeroU32;
use wgpu::rwh::{HasDisplayHandle, HasWindowHandle};

use crate::atlas::{Upload, atlas_size};
use crate::damage::{self, Damage};
use crate::gpu::{RenderError, fail};
use crate::raster::{Canvas, Texture, premultiplied};
use crate::scene::Scene;
use crate::wayland::Shm;

// softbuffer параметризован типами окна — прячем их за трейтом
trait Target {
    // доходит ли альфа кадра до композитора
    fn translucent(&self) -> bool;
    fn draw(&mut self, size: (u32, u32), paint: &mut dyn FnMut(Canvas<'_>, usize)) -> bool;
}

impl<D: HasDisplayHandle, W: HasWindowHandle> Target for softbuffer::Surface<D, W> {
    fn translucent(&self) -> bool {
        false
    }

    fn draw(&mut self, size: (u32, u32), paint: &mut dyn FnMut(Canvas<'_>, usize)) -> bool {
        let (Some(w), Some(h)) = (NonZeroU32::new(size.0), NonZeroU32::new(size.1)) else {
            return true;
        };
        if self.resize(w, h).is_err() {
            return false;
        }
        let Ok(mut buffer) = self.buffer_mut() else {
            return false;
        };
        let age = usize::from(buffer.age());
        let (width, height) = (size.0 as usize, size.1 as usize);
        let canvas = Canvas {
            pixels: &mut buffer,
            width,
            height,
            clip: 0..height,
        };
        paint(canvas, age);
        buffer.present().is_ok()
    }
}

impl<D: HasDisplayHandle, W: HasWindowHandle> Target for Shm<D, W> {
    fn translucent(&self) -> bool {
        true
    }

    fn draw(&mut self, size: (u32, u32), paint: &mut dyn FnMut(Canvas<'_>, usize)) -> bool {
        self.frame(size, paint)
    }
}

fn target<D, W>(display: D, window: W) -> Result<Box<dyn Target>, RenderError>
where
    D: HasDisplayHandle + Clone + 'static,
    W: HasWindowHandle + Clone + 'static,
{
    if let Some(shm) = Shm::new(display.clone(), window.clone()) {
        return Ok(Box::new(shm));
    }
    let context = softbuffer::Context::new(display).map_err(fail)?;
    let surface = softbuffer::Surface::new(&context, window).map_err(fail)?;
    Ok(Box::new(surface))
}

/// Поверхность окна и копия атласа глифов.
pub(crate) struct Cpu {
    target: Box<dyn Target>,
    atlas: Vec<u8>,
    damage: Damage,
    pub(crate) size: (u32, u32),
}

impl Cpu {
    pub(crate) fn new<D, W>(display: D, window: W, size: (u32, u32)) -> Result<Self, RenderError>
    where
        D: HasDisplayHandle + Clone + 'static,
        W: HasWindowHandle + Clone + 'static,
    {
        let side = atlas_size() as usize;
        Ok(Self {
            target: target(display, window)?,
            atlas: vec![0; side * side * 4],
            damage: Damage::default(),
            size,
        })
    }

    pub(crate) fn upload(&mut self, upload: &Upload) {
        let (slot, side) = (upload.slot, atlas_size() as usize);
        let row = slot.width as usize * 4;
        for (line, source) in upload.data.chunks_exact(row.max(1)).enumerate() {
            let at = ((slot.y as usize + line) * side + slot.x as usize) * 4;
            self.atlas[at..at + row].copy_from_slice(source);
        }
    }

    // старые буферы другого размера не годятся
    pub(crate) fn resize(&mut self, size: (u32, u32)) {
        if self.size != size {
            self.size = size;
            self.damage.forget();
        }
    }

    // прозрачность — только там, где вывод умеет альфу
    fn background(&self, scene: &Scene) -> u32 {
        let opacity = if self.target.translucent() {
            scene.look.opacity
        } else {
            1.0
        };
        premultiplied(scene.background, opacity)
    }

    pub(crate) fn present(&mut self, scene: &Scene) -> bool {
        let side = atlas_size() as usize;
        let atlas = Texture {
            data: &self.atlas,
            width: side,
            height: side,
        };
        let height = self.size.1 as usize;
        let next = damage::bands(scene, height);
        let history = &self.damage;
        let background = self.background(scene);
        let shown = self.target.draw(self.size, &mut |mut canvas, age| {
            let plan = history.plan(&next, age);
            shift(&mut canvas, &plan.copies);
            for lines in plan.paint {
                canvas.clip = lines;
                paint(&mut canvas, scene, atlas, background);
            }
        });
        if shown {
            self.damage.remember(next);
        } else {
            self.damage.forget();
        }
        shown
    }
}

// уехавшие при прокрутке строки уже нарисованы — переносим пиксели
fn shift(canvas: &mut Canvas<'_>, copies: &[(usize, std::ops::Range<usize>)]) {
    let width = canvas.width;
    for (from, to) in copies {
        let source = from * width..(from + to.len()) * width;
        canvas.pixels.copy_within(source, to.start * width);
    }
}

// порядок слоёв как в GPU: обои, текст, картинки программ, панели
fn paint(canvas: &mut Canvas<'_>, scene: &Scene, atlas: Texture<'_>, background: u32) {
    canvas.clear(background);
    images(canvas, scene, 0..scene.wallpaper);
    let quads = scene.quads.iter();
    quads.for_each(|quad| canvas.quad(quad, atlas));
    images(canvas, scene, scene.wallpaper..scene.images.quads.len());
    scene
        .overlay
        .iter()
        .for_each(|quad| canvas.quad(quad, atlas));
}

fn images(canvas: &mut Canvas<'_>, scene: &Scene, which: std::ops::Range<usize>) {
    for image in &scene.images.quads[which] {
        let (width, height) = image.picture.dimensions();
        image.picture.with_frame(image.frame, |data| {
            if width > 0 && height > 0 && data.len() >= width * height * 4 {
                let source = Texture {
                    data,
                    width,
                    height,
                };
                canvas.image(&image.quad, source);
            }
        });
    }
}

//! Вывод кадра без видеокарты: атлас в обычной памяти, окно через softbuffer.
//!
//! Vulkan в этом режиме не инициализируется вовсе, поэтому драйвер и `libLLVM`
//! в процесс не загружаются.

use std::num::NonZeroU32;
use wgpu::rwh::{HasDisplayHandle, HasWindowHandle};

use crate::atlas::{Upload, atlas_size};
use crate::gpu::{RenderError, fail};
use crate::raster::{Canvas, Texture};
use crate::scene::Scene;

// softbuffer параметризован типами окна — прячем их за трейтом
trait Target {
    fn draw(&mut self, size: (u32, u32), paint: &mut dyn FnMut(Canvas<'_>)) -> bool;
}

impl<D: HasDisplayHandle, W: HasWindowHandle> Target for softbuffer::Surface<D, W> {
    fn draw(&mut self, (width, height): (u32, u32), paint: &mut dyn FnMut(Canvas<'_>)) -> bool {
        let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else {
            return true;
        };
        if self.resize(w, h).is_err() {
            return false;
        }
        let Ok(mut buffer) = self.buffer_mut() else {
            return false;
        };
        paint(Canvas {
            pixels: &mut buffer,
            width: width as usize,
            height: height as usize,
        });
        buffer.present().is_ok()
    }
}

/// Поверхность окна и копия атласа глифов.
pub(crate) struct Cpu {
    target: Box<dyn Target>,
    atlas: Vec<u8>,
    pub(crate) size: (u32, u32),
}

impl Cpu {
    pub(crate) fn new<D, W>(display: D, window: W, size: (u32, u32)) -> Result<Self, RenderError>
    where
        D: HasDisplayHandle + 'static,
        W: HasWindowHandle + 'static,
    {
        let context = softbuffer::Context::new(display).map_err(fail)?;
        let surface = softbuffer::Surface::new(&context, window).map_err(fail)?;
        let side = atlas_size() as usize;
        Ok(Self {
            target: Box::new(surface),
            atlas: vec![0; side * side * 4],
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

    pub(crate) fn present(&mut self, scene: &Scene) -> bool {
        let side = atlas_size() as usize;
        let atlas = Texture {
            data: &self.atlas,
            width: side,
            height: side,
        };
        self.target.draw(self.size, &mut |mut canvas| {
            paint(&mut canvas, scene, atlas)
        })
    }
}

// порядок слоёв как в GPU: обои, текст, картинки программ, панели
fn paint(canvas: &mut Canvas<'_>, scene: &Scene, atlas: Texture<'_>) {
    canvas.pixels.fill(scene.background & 0x00ff_ffff);
    images(canvas, scene, 0..scene.wallpaper);
    scene.quads.iter().for_each(|quad| canvas.quad(quad, atlas));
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

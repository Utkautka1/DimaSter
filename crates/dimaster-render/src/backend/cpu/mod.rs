//! Вывод кадра без видеокарты: атлас в обычной памяти, Wayland (`wl_shm`)
//! и X11 (`libX11` `XPutImage`) напрямую через системные API.
//!
//! Vulkan в этом режиме не инициализируется вовсе, поэтому драйвер и `libLLVM`
//! в процесс не загружаются.

#[doc(hidden)]
pub mod damage;
pub mod lua_renderer;
#[doc(hidden)]
pub mod raster;
mod wayland;
mod x11;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::backend::RenderError;
use crate::backend::cpu::damage::Damage;
use crate::backend::cpu::lua_renderer::{CustomFrameRenderer, FrameBuffer, SceneQuad};
use crate::backend::cpu::raster::{Canvas, Texture, premultiplied_with};
use crate::backend::cpu::wayland::Shm;
use crate::backend::cpu::x11::X11Surface;
use crate::scene::Scene;
use crate::text::atlas::{Upload, atlas_size};

trait Target {
    fn draw(&mut self, size: (u32, u32), paint: &mut dyn FnMut(Canvas<'_>, usize)) -> bool;
}

impl<D: HasDisplayHandle, W: HasWindowHandle> Target for X11Surface<D, W> {
    fn draw(&mut self, size: (u32, u32), paint: &mut dyn FnMut(Canvas<'_>, usize)) -> bool {
        X11Surface::draw(self, size, paint)
    }
}

impl<D: HasDisplayHandle, W: HasWindowHandle> Target for Shm<D, W> {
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
    Ok(Box::new(X11Surface::new(display, window)?))
}

/// Поверхность окна и копия атласа глифов.
pub(crate) struct Cpu {
    target: Box<dyn Target>,
    atlas: Vec<u8>,
    atlas_side: usize,
    damage: Damage,
    custom: Option<Box<dyn CustomFrameRenderer>>,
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
            atlas_side: side,
            damage: Damage::default(),
            custom: None,
            size,
        })
    }

    pub(crate) fn set_custom(&mut self, custom: Option<Box<dyn CustomFrameRenderer>>) {
        self.custom = custom;
        self.damage = Damage::default();
    }

    pub(crate) fn ensure_atlas_size(&mut self, side: usize) -> bool {
        if self.atlas_side == side {
            return false;
        }
        self.atlas_side = side;
        self.atlas.resize(side * side * 4, 0);
        self.atlas.fill(0);
        self.damage.forget();
        true
    }

    pub(crate) fn upload(&mut self, upload: &Upload) {
        let (slot, side) = (upload.slot, self.atlas_side);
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

    pub(crate) fn present(&mut self, scene: &Scene) -> bool {
        let side = self.atlas_side;
        let atlas = Texture {
            data: &self.atlas,
            width: side,
            height: side,
        };
        let height = self.size.1 as usize;
        let next = damage::bands(scene, height);
        let history = &self.damage;
        let background = if scene.look.opaque_xrgb {
            0xff00_0000 | (scene.background & 0x00ff_ffff)
        } else {
            premultiplied_with(
                scene.background,
                scene.look.opacity,
                scene.look.premultiplied_alpha,
            )
        };
        let mut custom_failed = false;
        let custom = &mut self.custom;
        let shown = self.target.draw(self.size, &mut |mut canvas, age| {
            if let Some(renderer) = custom.as_mut() {
                let mut fb = FrameBuffer::new(
                    Canvas {
                        pixels: canvas.pixels,
                        width: canvas.width,
                        height: canvas.height,
                        clip: canvas.clip.clone(),
                    },
                    atlas,
                    &scene.quads,
                    &scene.overlay,
                    &scene.images.quads,
                    scene.wallpaper,
                    scene.look.antialiasing,
                    scene.look.color_glyphs,
                    scene.look.image_nearest,
                );
                let quads: Vec<SceneQuad> = scene
                    .quads
                    .iter()
                    .map(|q| SceneQuad {
                        x: q.position[0],
                        y: q.position[1],
                        w: q.size[0],
                        h: q.size[1],
                        color: q.color,
                        is_solid: q.uv[0] < 0.0,
                    })
                    .collect();
                match renderer.render(&mut fb, background, &quads) {
                    Ok(()) => return,
                    Err(e) => {
                        log::error!(
                            "Ошибка пользовательского рендерера '{}': {e}; возврат к стандартному CPU",
                            renderer.name()
                        );
                        custom_failed = true;
                        canvas.clip = 0..height;
                        paint(&mut canvas, scene, atlas, background);
                        return;
                    }
                }
            }
            if scene.look.damage_enabled {
                let plan = history.plan(&next, age);
                if scene.look.scroll_copy {
                    shift(&mut canvas, &plan.copies);
                }
                for lines in plan.paint {
                    canvas.clip = lines;
                    paint(&mut canvas, scene, atlas, background);
                }
            } else {
                canvas.clip = 0..height;
                paint(&mut canvas, scene, atlas, background);
            }
        });
        if custom_failed {
            self.custom = None;
            self.damage = Damage::default();
        }
        if shown && scene.look.frame_cache {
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
    let aa = scene.look.antialiasing;
    let cg = scene.look.color_glyphs;
    if scene.look.images_over_text {
        scene
            .quads
            .iter()
            .for_each(|quad| canvas.quad_styled(quad, atlas, aa, cg));
        images(canvas, scene, 0..scene.images.quads.len());
    } else {
        images(canvas, scene, 0..scene.wallpaper);
        scene
            .quads
            .iter()
            .for_each(|quad| canvas.quad_styled(quad, atlas, aa, cg));
        images(canvas, scene, scene.wallpaper..scene.images.quads.len());
    }
    scene
        .overlay
        .iter()
        .for_each(|quad| canvas.quad_styled(quad, atlas, aa, cg));
}

fn images(canvas: &mut Canvas<'_>, scene: &Scene, which: std::ops::Range<usize>) {
    let nearest = scene.look.image_nearest;
    for image in &scene.images.quads[which] {
        let (width, height) = image.picture.dimensions();
        image.picture.with_frame(image.frame, |data| {
            if width > 0 && height > 0 && data.len() >= width * height * 4 {
                let source = Texture {
                    data,
                    width,
                    height,
                };
                canvas.image_filtered(&image.quad, source, nearest);
            }
        });
    }
}

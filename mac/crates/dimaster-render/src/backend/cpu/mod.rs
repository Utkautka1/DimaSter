//! Вывод кадра без видеокарты: атлас в обычной памяти, Wayland (`wl_shm`)
//! и X11 (`libX11` `XPutImage`) на Linux, либо CoreGraphics/`CALayer` на macOS.
//!
//! Vulkan в этом режиме не инициализируется вовсе, поэтому драйвер и `libLLVM`
//! в процесс не загружаются.

#[doc(hidden)]
pub mod damage;
pub mod lua_renderer;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", test))]
mod macos_convert;
#[doc(hidden)]
pub mod raster;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
mod x11;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::backend::RenderError;
use crate::backend::cpu::damage::{Band, Damage};
use crate::backend::cpu::lua_renderer::{CustomFrameRenderer, FrameBuffer, SceneQuad};
#[cfg(target_os = "macos")]
use crate::backend::cpu::macos::MacosPresenter;
use crate::backend::cpu::raster::{Canvas, Texture, premultiplied_with};
#[cfg(target_os = "linux")]
use crate::backend::cpu::wayland::Shm;
#[cfg(target_os = "linux")]
use crate::backend::cpu::x11::X11Surface;
use crate::scene::Scene;
use crate::text::atlas::{Upload, atlas_size};

// Frame buffers are capped so invalid window geometry cannot trigger multi-gigabyte mappings.
pub(super) const MAX_FRAME_BYTES: usize = 256 * 1024 * 1024;

trait Target {
    fn draw(&mut self, size: (u32, u32), paint: &mut dyn FnMut(Canvas<'_>, usize)) -> bool;
}

#[cfg(target_os = "linux")]
impl<D: HasDisplayHandle, W: HasWindowHandle> Target for X11Surface<D, W> {
    fn draw(&mut self, size: (u32, u32), paint: &mut dyn FnMut(Canvas<'_>, usize)) -> bool {
        X11Surface::draw(self, size, paint)
    }
}

#[cfg(target_os = "linux")]
impl<D: HasDisplayHandle, W: HasWindowHandle> Target for Shm<D, W> {
    fn draw(&mut self, size: (u32, u32), paint: &mut dyn FnMut(Canvas<'_>, usize)) -> bool {
        self.frame(size, paint)
    }
}

#[cfg(target_os = "macos")]
impl<D: HasDisplayHandle, W: HasWindowHandle> Target for MacosPresenter<D, W> {
    fn draw(&mut self, size: (u32, u32), paint: &mut dyn FnMut(Canvas<'_>, usize)) -> bool {
        MacosPresenter::draw(self, size, paint)
    }
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "macos")]
fn target<D, W>(display: D, window: W) -> Result<Box<dyn Target>, RenderError>
where
    D: HasDisplayHandle + Clone + 'static,
    W: HasWindowHandle + Clone + 'static,
{
    Ok(Box::new(MacosPresenter::new(display, window)?))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn target<D, W>(_display: D, _window: W) -> Result<Box<dyn Target>, RenderError>
where
    D: HasDisplayHandle + Clone + 'static,
    W: HasWindowHandle + Clone + 'static,
{
    Err(crate::backend::fail(
        "CPU-вывод не поддерживается на этой платформе",
    ))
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
        let atlas = Texture {
            data: &self.atlas,
            width: self.atlas_side,
            height: self.atlas_side,
        };
        let next = damage::bands(scene, self.size.1 as usize);
        let (shown, custom_failed) = {
            let mut frame = FramePaint {
                scene,
                atlas,
                background: frame_background(scene),
                history: &self.damage,
                next: &next,
                custom: &mut self.custom,
                custom_failed: false,
            };
            let shown = self
                .target
                .draw(self.size, &mut |canvas, age| frame.paint(canvas, age));
            (shown, frame.custom_failed)
        };
        self.finish_present(shown, custom_failed, scene, next)
    }

    fn finish_present(
        &mut self,
        shown: bool,
        custom_failed: bool,
        scene: &Scene,
        next: Vec<Band>,
    ) -> bool {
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

fn frame_background(scene: &Scene) -> u32 {
    if scene.look.opaque_xrgb {
        0xff00_0000 | (scene.background & 0x00ff_ffff)
    } else {
        premultiplied_with(
            scene.background,
            scene.look.opacity,
            scene.look.premultiplied_alpha,
        )
    }
}

struct FramePaint<'a> {
    scene: &'a Scene,
    atlas: Texture<'a>,
    background: u32,
    history: &'a Damage,
    next: &'a [Band],
    custom: &'a mut Option<Box<dyn CustomFrameRenderer>>,
    custom_failed: bool,
}

impl FramePaint<'_> {
    fn paint(&mut self, canvas: Canvas<'_>, age: usize) {
        if self.custom.is_some() {
            self.paint_custom(canvas);
        } else {
            paint_standard(
                &mut { canvas },
                age,
                self.scene,
                self.atlas,
                self.background,
                self.history,
                self.next,
            );
        }
    }

    fn paint_custom(&mut self, mut canvas: Canvas<'_>) {
        let renderer = self.custom.as_mut().expect("checked above");
        let Err(error) = render_custom(
            renderer.as_mut(),
            &mut canvas,
            self.scene,
            self.atlas,
            self.background,
        ) else {
            return;
        };
        log::error!(
            "Пользовательский рендерер '{}' завершился с ошибкой: {error}; включён CPU fallback",
            renderer.name()
        );
        canvas.clip = 0..canvas.height;
        paint(&mut canvas, self.scene, self.atlas, self.background);
        self.custom_failed = true;
    }
}

fn render_custom(
    renderer: &mut dyn CustomFrameRenderer,
    canvas: &mut Canvas<'_>,
    scene: &Scene,
    atlas: Texture<'_>,
    background: u32,
) -> Result<(), String> {
    let buffer = custom_framebuffer(
        &mut *canvas.pixels,
        canvas.width,
        canvas.height,
        canvas.clip.clone(),
        scene,
        atlas,
    );
    let mut buffer = buffer;
    renderer.render(&mut buffer, background, &scene_quads(scene))
}

fn custom_framebuffer<'a>(
    pixels: &'a mut [u32],
    width: usize,
    height: usize,
    clip: std::ops::Range<usize>,
    scene: &'a Scene,
    atlas: Texture<'a>,
) -> FrameBuffer<'a> {
    FrameBuffer::new(
        Canvas {
            pixels,
            width,
            height,
            clip,
        },
        atlas,
        &scene.quads,
        &scene.overlay,
        &scene.images.quads,
        scene.wallpaper,
        scene.look.antialiasing,
        scene.look.color_glyphs,
        scene.look.image_nearest,
    )
}

fn scene_quads(scene: &Scene) -> Vec<SceneQuad> {
    scene
        .quads
        .iter()
        .map(|quad| SceneQuad {
            x: quad.position[0],
            y: quad.position[1],
            w: quad.size[0],
            h: quad.size[1],
            color: quad.color,
            is_solid: quad.uv[0] < 0.0,
        })
        .collect()
}

fn paint_standard(
    canvas: &mut Canvas<'_>,
    age: usize,
    scene: &Scene,
    atlas: Texture<'_>,
    background: u32,
    history: &Damage,
    next: &[Band],
) {
    if !scene.look.damage_enabled {
        canvas.clip = 0..canvas.height;
        paint(canvas, scene, atlas, background);
        return;
    }
    let plan = history.plan(next, age);
    if scene.look.scroll_copy {
        shift(canvas, &plan.copies);
    }
    for lines in plan.paint {
        canvas.clip = lines;
        paint(canvas, scene, atlas, background);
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
    let ta = scene.look.translucent_alpha;
    if scene.look.images_over_text {
        scene
            .quads
            .iter()
            .for_each(|quad| canvas.quad_styled_alpha(quad, atlas, aa, cg, ta));
        images(canvas, scene, 0..scene.images.quads.len());
    } else {
        images(canvas, scene, 0..scene.wallpaper);
        scene
            .quads
            .iter()
            .for_each(|quad| canvas.quad_styled_alpha(quad, atlas, aa, cg, ta));
        images(canvas, scene, scene.wallpaper..scene.images.quads.len());
    }
    scene
        .overlay
        .iter()
        .for_each(|quad| canvas.quad_styled_alpha(quad, atlas, aa, cg, ta));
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

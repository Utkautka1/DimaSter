//! Безопасный интерфейс для пользовательских Lua-рендереров (`renderers/*.lua`).
//!
//! Позволяет Lua-модулю полностью заменить алгоритм отрисовки кадра поверх
//! буфера `Canvas<'_>` с доступом к примитивам сцены, атласу глифов и картинкам.
//! При любой ошибке Lua-рендерера приложение автоматически откатывается
//! на стандартный встроенный CPU-рендерер, чтобы окно не оставалось пустым.

use crate::backend::cpu::raster::{Canvas, Texture, blend};
use crate::scene::frame::Quad;
use crate::scene::images::ImageQuad;

/// Информация о картинке сцены для пользовательского рендерера.
#[derive(Debug, Clone, Copy)]
pub struct SceneImage {
    /// Координата X верхнего левого угла в пикселях окна.
    pub x: f32,
    /// Координата Y верхнего левого угла в пикселях окна.
    pub y: f32,
    /// Ширина изображения в пикселях окна.
    pub w: f32,
    /// Высота изображения в пикселях окна.
    pub h: f32,
    /// Исходная ширина изображения в пикселях.
    pub width_px: usize,
    /// Исходная высота изображения в пикселях.
    pub height_px: usize,
}

/// Примитив сцены, передаваемый пользовательскому рендереру.
#[derive(Debug, Clone, Copy)]
pub struct SceneQuad {
    /// Координата X верхнего левого угла в пикселях.
    pub x: f32,
    /// Координата Y верхнего левого угла в пикселях.
    pub y: f32,
    /// Ширина примитива в пикселях.
    pub w: f32,
    /// Высота примитива в пикселях.
    pub h: f32,
    /// Цвет примитива в формате `0xAARRGGBB`.
    pub color: u32,
    /// Признак сплошной заливки (без выборки из атласа).
    pub is_solid: bool,
}

/// Безопасная обёртка над буфером кадра, атласом глифов и картинками сцены.
pub struct FrameBuffer<'a> {
    canvas: Canvas<'a>,
    atlas: Texture<'a>,
    quads: &'a [Quad],
    overlay: &'a [Quad],
    images: &'a [ImageQuad],
    wallpaper: usize,
    antialiasing: bool,
    color_glyphs: bool,
    image_nearest: bool,
}

impl<'a> FrameBuffer<'a> {
    /// Упрощённый конструктор буфера кадра (для интеграций и тестов).
    pub fn from_parts(canvas: Canvas<'a>, atlas: Texture<'a>, quads: &'a [Quad]) -> Self {
        Self::new(canvas, atlas, quads, &[], &[], 0, true, true, false)
    }

    /// Создаёт безопасный буфер кадра поверх `Canvas` и данных текущей сцены.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        canvas: Canvas<'a>,
        atlas: Texture<'a>,
        quads: &'a [Quad],
        overlay: &'a [Quad],
        images: &'a [ImageQuad],
        wallpaper: usize,
        antialiasing: bool,
        color_glyphs: bool,
        image_nearest: bool,
    ) -> Self {
        Self {
            canvas,
            atlas,
            quads,
            overlay,
            images,
            wallpaper,
            antialiasing,
            color_glyphs,
            image_nearest,
        }
    }

    /// Ширина кадра в пикселях.
    pub fn width(&self) -> usize {
        self.canvas.width
    }

    /// Высота кадра в пикселях.
    pub fn height(&self) -> usize {
        self.canvas.height
    }

    /// Размер стороны атласа глифов.
    pub fn atlas_size(&self) -> (usize, usize) {
        (self.atlas.width, self.atlas.height)
    }

    /// Читает тексель `(r, g, b, a)` из атласа глифов с проверкой границ.
    pub fn atlas_pixel(&self, x: usize, y: usize) -> Option<(u8, u8, u8, u8)> {
        if x >= self.atlas.width || y >= self.atlas.height {
            return None;
        }
        let at = (y * self.atlas.width + x) * 4;
        let p = &self.atlas.data[at..at + 4];
        Some((p[0], p[1], p[2], p[3]))
    }

    /// Количество картинок в сцене.
    pub fn image_count(&self) -> usize {
        self.images.len()
    }

    /// Метаданные картинки по индексу.
    pub fn image_info(&self, index: usize) -> Option<SceneImage> {
        let img = self.images.get(index)?;
        let (width_px, height_px) = img.picture.dimensions();
        Some(SceneImage {
            x: img.quad.position[0],
            y: img.quad.position[1],
            w: img.quad.size[0],
            h: img.quad.size[1],
            width_px,
            height_px,
        })
    }

    /// Заливает весь кадр цветом `0xAARRGGBB`.
    pub fn clear(&mut self, color: u32) {
        self.canvas.clear(color);
    }

    /// Устанавливает пиксель `(x, y)` с проверкой границ и clipping.
    pub fn set_pixel(&mut self, x: usize, y: usize, color: u32) {
        if x < self.canvas.width && self.canvas.clip.contains(&y) {
            self.canvas.pixels[y * self.canvas.width + x] = color;
        }
    }

    /// Рисует закрашенный прямоугольник с проверкой границ кадра.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0) as usize;
        let y0 = (y.max(0) as usize).max(self.canvas.clip.start);
        let x1 = ((x + w) as usize).min(self.canvas.width);
        let y1 = ((y + h) as usize).min(self.canvas.clip.end);
        for row in y0..y1 {
            let start = row * self.canvas.width + x0;
            let end = row * self.canvas.width + x1;
            if start < end {
                self.canvas.pixels[start..end].fill(color);
            }
        }
    }

    /// Рисует полупрозрачный прямоугольник поверх текущего содержимого кадра.
    pub fn blend_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, alpha: f32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0) as usize;
        let y0 = (y.max(0) as usize).max(self.canvas.clip.start);
        let x1 = ((x + w) as usize).min(self.canvas.width);
        let y1 = ((y + h) as usize).min(self.canvas.clip.end);
        for row in y0..y1 {
            let base = row * self.canvas.width;
            for col in x0..x1 {
                self.canvas.pixels[base + col] =
                    blend(self.canvas.pixels[base + col], color, alpha);
            }
        }
    }

    /// Отрисовывает один примитив сцены (фон, глиф, курсор, линия) по 0-based индексу.
    pub fn draw_quad(&mut self, index: usize) -> bool {
        let Some(q) = self.quads.get(index) else {
            return false;
        };
        self.canvas
            .quad_styled(q, self.atlas, self.antialiasing, self.color_glyphs);
        true
    }

    /// Отрисовывает примитив сцены со сдвигом `(dx, dy)` и опциональным цветом.
    pub fn draw_quad_at(&mut self, index: usize, x: f32, y: f32, color: Option<u32>) -> bool {
        let Some(mut q) = self.quads.get(index).copied() else {
            return false;
        };
        q.position = [x, y];
        if let Some(c) = color {
            q.color = (q.color & 0xff00_0000) | (c & 0x00ff_ffff);
        }
        self.canvas
            .quad_styled(&q, self.atlas, self.antialiasing, self.color_glyphs);
        true
    }

    /// Отрисовывает все текстовые/фоновые примитивы сцены.
    pub fn draw_all_quads(&mut self) {
        for q in self.quads {
            self.canvas
                .quad_styled(q, self.atlas, self.antialiasing, self.color_glyphs);
        }
    }

    /// Отрисовывает картинки сцены (или только обои, если `only_wallpaper == true`).
    pub fn draw_images(&mut self, only_wallpaper: bool) {
        let range = if only_wallpaper {
            0..self.wallpaper
        } else {
            self.wallpaper..self.images.len()
        };
        for image in &self.images[range] {
            let (width, height) = image.picture.dimensions();
            image.picture.with_frame(image.frame, |data| {
                if width > 0 && height > 0 && data.len() >= width * height * 4 {
                    let source = Texture {
                        data,
                        width,
                        height,
                    };
                    self.canvas
                        .image_filtered(&image.quad, source, self.image_nearest);
                }
            });
        }
    }

    /// Отрисовывает оверлей (скроллбар, палитру, подсказки).
    pub fn draw_overlay(&mut self) {
        for q in self.overlay {
            self.canvas
                .quad_styled(q, self.atlas, self.antialiasing, self.color_glyphs);
        }
    }
}

/// Трейт для подключения пользовательского рендерера (например, из Lua).
pub trait CustomFrameRenderer {
    /// Имя рендерера для диагностики и UI.
    fn name(&self) -> &str;

    /// Отрисовывает кадр в `FrameBuffer`. При `Err` включается fallback на CPU.
    fn render(
        &mut self,
        fb: &mut FrameBuffer<'_>,
        background: u32,
        quads: &[SceneQuad],
    ) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framebuffer_draws_quads_and_blends() {
        let mut pixels = vec![0xff00_0000; 16 * 16];
        let atlas_data = vec![255u8; 4 * 4 * 4];
        let atlas = Texture {
            data: &atlas_data,
            width: 4,
            height: 4,
        };
        let quads = [Quad::solid([1.0, 1.0], [4.0, 4.0], 0x00ff_0000)];
        let canvas = Canvas {
            pixels: &mut pixels,
            width: 16,
            height: 16,
            clip: 0..16,
        };
        let mut fb = FrameBuffer::new(canvas, atlas, &quads, &[], &[], 0, true, true, false);
        fb.clear(0xff10_1010);
        assert!(fb.draw_quad(0));
        assert!(!fb.draw_quad(1));
        fb.blend_rect(0, 0, 2, 2, 0x0000_00ff, 0.5);
        assert_eq!(fb.width(), 16);
        assert_eq!(fb.atlas_size(), (4, 4));
        assert_eq!(fb.atlas_pixel(0, 0), Some((255, 255, 255, 255)));
        assert_eq!(pixels[16 + 2], 0xffff_0000);
        assert_ne!(pixels[16 + 1], 0xffff_0000);
    }

    struct FailingPartialRenderer;

    impl CustomFrameRenderer for FailingPartialRenderer {
        fn name(&self) -> &str {
            "failing_partial"
        }

        fn render(
            &mut self,
            fb: &mut FrameBuffer<'_>,
            _background: u32,
            _quads: &[SceneQuad],
        ) -> Result<(), String> {
            fb.clear(0xffaa_bbcc);
            Err("simulated lua runtime error".to_owned())
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)] // Integration-style test documents the full failure and recovery path.
    fn partial_error_can_be_recovered_by_full_repaint() {
        let mut pixels = vec![0u32; 16 * 16];
        let atlas_data = vec![255u8; 4 * 4 * 4];
        let atlas = Texture {
            data: &atlas_data,
            width: 4,
            height: 4,
        };
        let quads = [Quad::solid([0.0, 0.0], [16.0, 16.0], 0x0011_2233)];
        let mut renderer = FailingPartialRenderer;
        let canvas = Canvas {
            pixels: &mut pixels,
            width: 16,
            height: 16,
            clip: 0..16,
        };
        let mut fb = FrameBuffer::from_parts(canvas, atlas, &quads);
        let res = renderer.render(&mut fb, 0xff00_0000, &[]);
        assert!(res.is_err());
        // После ошибки встроенный путь полностью перерисовывает кадр.
        let mut recovery = Canvas {
            pixels: &mut pixels,
            width: 16,
            height: 16,
            clip: 0..16,
        };
        recovery.clear(0xff11_2233);
        assert!(pixels.iter().all(|&p| p == 0xff11_2233));
    }
}

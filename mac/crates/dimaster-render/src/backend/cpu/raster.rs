//! Растеризация списка прямоугольников процессором — то же, что делает `shader.wgsl`.
//!
//! Формулы краёв и смешивания повторяют шейдер, чтобы оба рендера выглядели
//! одинаково. Пиксели хранят цвет, уже умноженный на альфу.

use crate::scene::frame::{LINE, Quad, TRANSLUCENT};

const COLOR_GLYPH: u32 = 1 << 24;

/// Кадр в пикселях 0xAARRGGBB с умноженной альфой.
pub struct Canvas<'a> {
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub height: usize,
    /// Строки, в которые разрешено рисовать.
    pub clip: std::ops::Range<usize>,
}

/// Пиксели RGBA: атлас глифов или кадр картинки.
#[derive(Clone, Copy)]
pub struct Texture<'a> {
    pub data: &'a [u8],
    pub width: usize,
    pub height: usize,
}

impl Texture<'_> {
    fn texel(&self, x: usize, y: usize) -> (u32, f32) {
        let at = (y.min(self.height - 1) * self.width + x.min(self.width - 1)) * 4;
        let p = &self.data[at..at + 4];
        let color = u32::from_be_bytes([0, p[0], p[1], p[2]]);
        (color, f32::from(p[3]) / 255.0)
    }

    fn texel_bilinear(&self, fx: f32, fy: f32) -> (u32, f32) {
        let x0 = (fx.floor().max(0.0) as usize).min(self.width - 1);
        let y0 = (fy.floor().max(0.0) as usize).min(self.height - 1);
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let tx = fx - fx.floor();
        let ty = fy - fy.floor();
        let (c00, a00) = self.texel(x0, y0);
        let (c10, a10) = self.texel(x1, y0);
        let (c01, a01) = self.texel(x0, y1);
        let (c11, a11) = self.texel(x1, y1);
        let lerp = |v00: f32, v10: f32, v01: f32, v11: f32| {
            let top = v00 + (v10 - v00) * tx;
            let bot = v01 + (v11 - v01) * tx;
            top + (bot - top) * ty
        };
        let ch = |shift: u32| {
            let v = lerp(
                ((c00 >> shift) & 255) as f32,
                ((c10 >> shift) & 255) as f32,
                ((c01 >> shift) & 255) as f32,
                ((c11 >> shift) & 255) as f32,
            );
            (v.round().clamp(0.0, 255.0) as u32) << shift
        };
        (ch(16) | ch(8) | ch(0), lerp(a00, a10, a01, a11))
    }
}

// непрозрачный пиксель из цвета, в старшем байте которого лежат флаги
fn solid_pixel(color: u32) -> u32 {
    color | 0xff00_0000
}

/// Фон окна заданной непрозрачности (premultiplied или straight alpha).
pub fn premultiplied_with(color: u32, opacity: f32, premultiply: bool) -> u32 {
    if !premultiply {
        let a = (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        return (a << 24) | (color & 0x00ff_ffff);
    }
    premultiplied(color, opacity)
}

/// Фон окна заданной непрозрачности.
pub fn premultiplied(color: u32, opacity: f32) -> u32 {
    let a = (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    let channel = |shift: u32| ((((color >> shift) & 255) * a + 127) / 255) << shift;
    (a << 24) | channel(16) | channel(8) | channel(0)
}

fn blend_u8(under: u32, over: u32, a: u32) -> u32 {
    let over = solid_pixel(over);
    if a == 255 {
        return over;
    }
    let ch = |shift: u32| {
        let (u, o) = ((under >> shift) & 255, (over >> shift) & 255);
        ((u * (255 - a) + o * a + 127) / 255) << shift
    };
    ch(24) | ch(16) | ch(8) | ch(0)
}

pub(crate) fn blend(under: u32, over: u32, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    blend_u8(under, over, a)
}

// сглаженный край прямоугольника со скруглёнными углами
fn rounded([x, y]: [f32; 2], [w, h]: [f32; 2], radius: f32) -> f32 {
    let r = radius.min(w.min(h) * 0.5);
    if r <= 0.0 {
        return 1.0;
    }
    let qx = (x - w * 0.5).abs() - (w * 0.5 - r);
    let qy = (y - h * 0.5).abs() - (h * 0.5 - r);
    let distance = qx.max(0.0).hypot(qy.max(0.0)) - r;
    (0.5 - distance).clamp(0.0, 1.0)
}

// сглаженный отрезок от угла к углу
fn stroke([x, mut y]: [f32; 2], [w, h]: [f32; 2], width: f32, rising: bool) -> f32 {
    if rising {
        y = h - y;
    }
    let half = width * 0.5;
    let (ax, ay) = (w - width, h - width);
    let (ox, oy) = (x - half, y - half);
    let t = ((ox * ax + oy * ay) / (ax * ax + ay * ay).max(0.0001)).clamp(0.0, 1.0);
    (half - (ox - ax * t).hypot(oy - ay * t) + 0.5).clamp(0.0, 1.0)
}

// пиксели, центры которых накрыты отрезком [from, from + len)
fn covered(from: f32, len: f32, limit: usize) -> std::ops::Range<usize> {
    let edge = |v: f32| ((v - 0.5).ceil().max(0.0) as usize).min(limit);
    edge(from)..edge(from + len)
}

impl Canvas<'_> {
    fn lines(&self, quad: &Quad) -> std::ops::Range<usize> {
        let rows = covered(quad.position[1], quad.size[1], self.height);
        rows.start.max(self.clip.start)..rows.end.min(self.clip.end)
    }

    /// Заливает разрешённые строки фоном.
    pub fn clear(&mut self, color: u32) {
        let range = self.clip.start * self.width..self.clip.end * self.width;
        self.pixels[range].fill(color);
    }

    // вызывает `shade` для каждого видимого пикселя с позицией внутри прямоугольника
    fn each(&mut self, quad: &Quad, shade: impl Fn(u32, [f32; 2]) -> u32) {
        let [left, top] = quad.position;
        let columns = covered(left, quad.size[0], self.width);
        for y in self.lines(quad) {
            let local_y = y as f32 + 0.5 - top;
            for x in columns.clone() {
                let pixel = &mut self.pixels[y * self.width + x];
                *pixel = shade(*pixel, [x as f32 + 0.5 - left, local_y]);
            }
        }
    }

    /// Заливка, отрезок или глиф из атласа.
    pub fn quad(&mut self, quad: &Quad, atlas: Texture<'_>) {
        self.quad_styled(quad, atlas, true, true);
    }

    /// Заливка, отрезок или глиф из атласа с учётом настроек сглаживания и цветных глифов.
    pub fn quad_styled(
        &mut self,
        quad: &Quad,
        atlas: Texture<'_>,
        antialiasing: bool,
        color_glyphs: bool,
    ) {
        self.quad_styled_alpha(quad, atlas, antialiasing, color_glyphs, 0.35);
    }

    /// Заливка, отрезок или глиф из атласа с заданной альфой для `TRANSLUCENT`.
    pub fn quad_styled_alpha(
        &mut self,
        quad: &Quad,
        atlas: Texture<'_>,
        antialiasing: bool,
        color_glyphs: bool,
        translucent_alpha: f32,
    ) {
        if quad.uv[0] < 0.0 {
            self.solid(quad, translucent_alpha.clamp(0.0, 1.0));
        } else {
            self.glyph_styled(quad, atlas, antialiasing, color_glyphs);
        }
    }

    fn solid(&mut self, quad: &Quad, translucent_alpha: f32) {
        let base = if quad.color & TRANSLUCENT != 0 {
            translucent_alpha
        } else {
            1.0
        };
        let alpha = base * -quad.uv[0];
        let (color, size, shape) = (quad.color, quad.size, quad.uv[1]);
        if color & LINE != 0 {
            let rising = color & crate::scene::frame::RISING != 0;
            self.each(quad, |under, at| {
                blend(under, color, alpha * stroke(at, size, shape, rising))
            });
        } else if shape <= 0.0 && alpha >= 1.0 {
            self.fill(quad);
        } else {
            self.each(quad, |under, at| {
                blend(under, color, alpha * rounded(at, size, shape))
            });
        }
    }

    // непрозрачный фон ячеек — самый частый случай, заливаем строками
    fn fill(&mut self, quad: &Quad) {
        let columns = covered(quad.position[0], quad.size[0], self.width);
        if columns.start >= columns.end {
            return;
        }
        for y in self.lines(quad) {
            let start = y * self.width;
            self.pixels[start + columns.start..start + columns.end].fill(solid_pixel(quad.color));
        }
    }

    fn glyph_styled(
        &mut self,
        quad: &Quad,
        atlas: Texture<'_>,
        antialiasing: bool,
        color_glyphs: bool,
    ) {
        let own_colors = color_glyphs && (quad.color & COLOR_GLYPH != 0);
        let (color, [u, v]) = (quad.color, quad.uv);
        self.each(quad, |under, [x, y]| {
            let (texel, mut alpha) = atlas.texel((u + x) as usize, (v + y) as usize);
            if !antialiasing {
                alpha = if alpha >= 0.5 { 1.0 } else { 0.0 };
            }
            if alpha == 0.0 {
                return under;
            }
            blend(under, if own_colors { texel } else { color }, alpha)
        });
    }

    /// Картинка, растянутая на прямоугольник; выборка по ближайшему пикселю.
    pub fn image(&mut self, quad: &Quad, source: Texture<'_>) {
        let strength = (quad.color & 255) as f32 / 255.0;
        let ([u, v], [uw, vh], [w, h]) = (quad.uv, quad.uv_size, quad.size);
        let (sw, sh) = (source.width as f32, source.height as f32);
        self.each(quad, |under, [x, y]| {
            let column = ((u + x / w * uw) * sw) as usize;
            let (texel, alpha) = source.texel(column, ((v + y / h * vh) * sh) as usize);
            blend(under, texel, alpha * strength)
        });
    }

    /// Картинка с выбором режима фильтрации (`nearest` или билинейная).
    pub fn image_filtered(&mut self, quad: &Quad, source: Texture<'_>, nearest: bool) {
        if nearest {
            return self.image(quad, source);
        }
        let strength = (quad.color & 255) as f32 / 255.0;
        let ([u, v], [uw, vh], [w, h]) = (quad.uv, quad.uv_size, quad.size);
        let (sw, sh) = (source.width as f32, source.height as f32);
        self.each(quad, |under, [x, y]| {
            let fx = (u + x / w * uw) * sw;
            let fy = (v + y / h * vh) * sh;
            let (texel, alpha) = source.texel_bilinear(fx, fy);
            blend(under, texel, alpha * strength)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMPTY: Texture<'static> = Texture {
        data: &[0; 4],
        width: 1,
        height: 1,
    };

    #[test]
    fn solid_quad_is_clipped_to_canvas() {
        let mut pixels = vec![0; 16];
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: 4,
            height: 4,
            clip: 0..4,
        };
        let mut quad = Quad::solid([2.0, -1.0], [10.0, 2.0], 0x00ff_0000);
        quad.uv = [-1.0, 0.0];
        canvas.quad(&quad, EMPTY);
        assert_eq!(&pixels[..4], &[0, 0, 0xffff_0000, 0xffff_0000]);
        assert!(pixels[4..].iter().all(|&p| p == 0));
    }

    #[test]
    fn clip_limits_drawn_lines() {
        let mut pixels = vec![0; 4];
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: 1,
            height: 4,
            clip: 1..3,
        };
        canvas.quad(&Quad::solid([0.0, 0.0], [1.0, 4.0], 7), EMPTY);
        assert_eq!(pixels, [0, 0xff00_0007, 0xff00_0007, 0]);
    }

    #[test]
    fn half_alpha_mixes_colors() {
        assert_eq!(blend(0xff00_0000, 0x00ff_ffff, 0.5), 0xff80_8080);
    }

    #[test]
    fn translucent_background_keeps_alpha_under_text() {
        let background = premultiplied(0x00ff_8000, 0.5);
        assert_eq!(background, 0x8080_4000);
        assert_eq!(blend(background, 0x00ff_ffff, 1.0), 0xffff_ffff);
        assert_eq!(blend(background, 0, 0.0), background);
    }

    #[test]
    fn translucent_quad_uses_custom_alpha() {
        let mut pixels = vec![0xff00_0000; 1];
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: 1,
            height: 1,
            clip: 0..1,
        };
        let mut quad = Quad::solid([0.0, 0.0], [1.0, 1.0], 0x00ff_ffff | TRANSLUCENT);
        quad.uv = [-1.0, 0.0];
        canvas.quad_styled_alpha(&quad, EMPTY, true, true, 0.5);
        assert_eq!(pixels[0], 0xff80_8080);
    }
}

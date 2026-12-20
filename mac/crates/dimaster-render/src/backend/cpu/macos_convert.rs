//! Кросс-платформенные помощники преобразования пикселей и прямоугольников для macOS.
//!
//! Модуль не содержит `unsafe`-кода и тестируется на Linux, чтобы гарантировать
//! корректную упаковку BGRA32/RGBA32, предумножение альфы, обрезку по границам
//! окна и переворот оси Y под нижний левый угол CoreGraphics (`CGRect`).

#![forbid(unsafe_code)]

#[cfg(test)]
use std::ops::Range;

/// Формат упаковки 32-битных пикселей для CoreGraphics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelLayout {
    /// Порядок байт `[B, G, R, A]` — нативный для macOS (`32Little | PremultipliedFirst`).
    Bgra32,
    /// Порядок байт `[R, G, B, A]` (`32Big | PremultipliedLast`).
    #[cfg(test)]
    Rgba32,
}

/// Прямоугольник в координатах CoreGraphics (начало в левом нижнем углу).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoreRect {
    /// Координата левого края в пикселях.
    pub x: f64,
    /// Координата нижнего края в пикселях (после переворота оси Y).
    pub y: f64,
    /// Ширина прямоугольника в пикселях.
    pub width: f64,
    /// Высота прямоугольника в пикселях.
    pub height: f64,
}

/// Вычисляет размер буфера RGBA/BGRA в байтах с проверкой переполнения и лимита.
///
/// Возвращает `None`, если хотя бы одно измерение равно нулю, происходит
/// переполнение `usize` или итоговый объём превышает `max_bytes`.
pub fn buffer_byte_len(size: (u32, u32), max_bytes: usize) -> Option<usize> {
    let width = usize::try_from(size.0).ok()?;
    let height = usize::try_from(size.1).ok()?;
    let pixels = width.checked_mul(height)?;
    let bytes = pixels.checked_mul(4)?;
    (bytes > 0 && bytes <= max_bytes).then_some(bytes)
}

/// Предумножает цветовой канал на альфа-канал с округлением к ближайшему целому.
fn premul_channel(channel: u8, alpha: u8) -> u8 {
    let product = u32::from(channel) * u32::from(alpha) + 127;
    (product / 255) as u8
}

/// Преобразует один пиксель `0xAARRGGBB` в 4 байта выбранного формата.
///
/// При `already_premultiplied == false` каналы RGB умножаются на альфу,
/// поскольку CoreGraphics требует предумноженные значения для композитинга.
/// При `already_premultiplied == true` каналы ограничиваются сверху значением альфы,
/// чтобы исключить пересвет при округлении в промежуточных фильтрах.
fn pack_pixel(argb: u32, layout: PixelLayout, already_premultiplied: bool) -> [u8; 4] {
    let [a, raw_r, raw_g, raw_b] = argb.to_be_bytes();
    let (r, g, b) = if already_premultiplied {
        (raw_r.min(a), raw_g.min(a), raw_b.min(a))
    } else {
        (
            premul_channel(raw_r, a),
            premul_channel(raw_g, a),
            premul_channel(raw_b, a),
        )
    };
    match layout {
        PixelLayout::Bgra32 => [b, g, r, a],
        #[cfg(test)]
        PixelLayout::Rgba32 => [r, g, b, a],
    }
}

/// Конвертирует буфер пикселей `0xAARRGGBB` в байты для `CGImageCreate`.
///
/// Целевой буфер `dst` переиспользуется между кадрами, чтобы избежать лишних
/// аллокаций на каждый тик отрисовки.
pub fn convert_argb_to_bytes(
    src: &[u32],
    dst: &mut Vec<u8>,
    layout: PixelLayout,
    already_premultiplied: bool,
) {
    dst.clear();
    dst.reserve(src.len().saturating_mul(4));
    for &pixel in src {
        dst.extend_from_slice(&pack_pixel(pixel, layout, already_premultiplied));
    }
}

/// Переводит координату Y из верхнего левого начала координат в нижнее левое.
///
/// Использует насыщающую арифметику, чтобы выход прямоугольника за нижний край
/// экрана не приводил к целочисленному переполнению.
#[cfg(test)]
pub fn flip_y(y_top: u32, height: u32, total_height: u32) -> u32 {
    total_height.saturating_sub(y_top.saturating_add(height))
}

/// Обрезает прямоугольник по размерам буфера и переводит его в координаты `CGRect`.
///
/// Возвращает `None`, если после обрезки ширина или высота стали нулевыми.
#[cfg(test)]
pub fn clamp_dirty_rect(
    x: u32,
    y_top: u32,
    width: u32,
    height: u32,
    bounds: (u32, u32),
) -> Option<CoreRect> {
    let clamped_x = x.min(bounds.0);
    let clamped_y = y_top.min(bounds.1);
    let clamped_w = width.min(bounds.0.saturating_sub(clamped_x));
    let clamped_h = height.min(bounds.1.saturating_sub(clamped_y));
    if clamped_w == 0 || clamped_h == 0 {
        return None;
    }
    let y_bottom = flip_y(clamped_y, clamped_h, bounds.1);
    Some(CoreRect {
        x: f64::from(clamped_x),
        y: f64::from(y_bottom),
        width: f64::from(clamped_w),
        height: f64::from(clamped_h),
    })
}

/// Преобразует диапазоны изменённых строк в список `CoreRect` на всю ширину кадра.
#[cfg(test)]
pub fn bands_to_dirty_rects(bands: &[Range<usize>], bounds: (u32, u32)) -> Vec<CoreRect> {
    bands
        .iter()
        .filter_map(|band| {
            let y_top = u32::try_from(band.start).ok()?;
            let height = u32::try_from(band.end.saturating_sub(band.start)).ok()?;
            clamp_dirty_rect(0, y_top, bounds.0, height, bounds)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_straight_argb_to_premultiplied_bgra32() {
        let src = [0x80ff_8000, 0x00ff_ff00, 0xff11_2233];
        let mut dst = Vec::new();
        convert_argb_to_bytes(&src, &mut dst, PixelLayout::Bgra32, false);
        assert_eq!(
            dst,
            [
                0, 64, 128, 128, // полупрозрачный оранжевый
                0, 0, 0,
                0, // полностью прозрачный пиксель обнулён
                0x33, 0x22, 0x11,
                0xff, // непрозрачный пиксель без изменений
            ]
        );
    }

    #[test]
    fn converts_argb_to_rgba32_and_clamps_premul_channels() {
        let src = [0x80ff_40aa];
        let mut dst = Vec::new();
        convert_argb_to_bytes(&src, &mut dst, PixelLayout::Rgba32, true);
        assert_eq!(dst, [0x80, 0x40, 0x80, 0x80]);
    }

    #[test]
    fn flip_y_handles_top_middle_bottom_and_overflow() {
        assert_eq!(flip_y(0, 20, 100), 80);
        assert_eq!(flip_y(30, 40, 100), 30);
        assert_eq!(flip_y(80, 20, 100), 0);
        assert_eq!(flip_y(90, 30, 100), 0);
        assert_eq!(flip_y(u32::MAX, 10, 100), 0);
    }

    #[test]
    fn clamp_dirty_rect_clips_and_rejects_empty() {
        let rect = clamp_dirty_rect(80, 70, 50, 50, (100, 100));
        assert_eq!(
            rect,
            Some(CoreRect {
                x: 80.0,
                y: 0.0,
                width: 20.0,
                height: 30.0,
            })
        );
        assert_eq!(clamp_dirty_rect(100, 0, 10, 10, (100, 100)), None);
        assert_eq!(clamp_dirty_rect(0, 10, 0, 10, (100, 100)), None);
    }

    #[test]
    fn bands_to_dirty_rects_skips_empty_and_flips_y() {
        let bands = [0..10, 20..20, 90..120];
        let rects = bands_to_dirty_rects(&bands, (200, 100));
        assert_eq!(
            rects,
            vec![
                CoreRect {
                    x: 0.0,
                    y: 90.0,
                    width: 200.0,
                    height: 10.0,
                },
                CoreRect {
                    x: 0.0,
                    y: 0.0,
                    width: 200.0,
                    height: 10.0,
                },
            ]
        );
    }

    #[test]
    fn buffer_byte_len_enforces_limits() {
        assert_eq!(buffer_byte_len((0, 10), 1024), None);
        assert_eq!(buffer_byte_len((16, 16), 1024), Some(1024));
        assert_eq!(buffer_byte_len((16, 17), 1024), None);
        assert_eq!(buffer_byte_len((u32::MAX, u32::MAX), usize::MAX), None);
    }
}

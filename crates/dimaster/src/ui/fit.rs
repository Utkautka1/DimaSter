//! Подбор кегля под ширину окна: в узком окне шрифт уменьшается, чтобы макеты
//! вроде `fetch` помещались целиком. Колонки считаются по настоящим метрикам:
//! ширина ячейки округляется до пикселя и растёт не строго пропорционально.

use crate::storage::settings;
use crate::app::view::View;

/// Первый кегль не выше `base`, при котором помещается `wanted` колонок;
/// `min` — если не помещается ни один.
fn largest(base: f32, min: f32, wanted: u32, mut columns: impl FnMut(f32) -> u32) -> f32 {
    let step = dimaster_limits::FONT_FIT_STEP_TENTHS.get() as f32 / 10.0;
    let mut points = base;
    while columns(points) < wanted && points > min {
        points = (points - step).max(min);
    }
    points
}

impl View {
    /// Применяет подобранный кегль; ручной масштаб (`Ctrl+=`) важнее подбора.
    pub(crate) fn fit_font(&mut self, width: u32) {
        let (wanted, min) = (self.config.fit_columns, self.config.fit_min_size);
        if wanted == 0 || self.zoom != 0.0 || width == 0 {
            return;
        }
        let scale = self.window.scale_factor();
        let inner = width.saturating_sub(self.config.padding.0 * 2);
        let base = self.config.font_size;
        let before = self.fonts.metrics();
        let fonts = &mut self.fonts;
        let points = largest(base, min.min(base), wanted, |points| {
            fonts.set_size(settings::font_pixels(points, scale));
            inner / fonts.metrics().cell_width.max(1)
        });
        self.shown_points = points;
        if self.fonts.metrics() != before {
            self.renderer.reset_glyphs();
            // высота своей рамки и полей зависит от размера ячейки
            self.apply_to_terminal();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_only_as_much_as_needed() {
        // 800 пикселей, ячейка шириной в кегль
        let columns = |points: f32| (800.0 / points) as u32;
        assert_eq!(largest(11.0, 6.0, 70, columns), 11.0);
        assert_eq!(largest(11.0, 6.0, 90, columns), 8.5);
        assert_eq!(largest(11.0, 6.0, 500, columns), 6.0);
    }
}

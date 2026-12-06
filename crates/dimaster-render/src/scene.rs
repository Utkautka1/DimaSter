//! Собранный кадр, общий для GPU и CPU.

use dimaster_font::FontSystem;
use dimaster_grid::Terminal;
use dimaster_i18n::t;

use crate::appearance::Appearance;
use crate::atlas::Atlas;
use crate::frame::{Builder, Quad, Viewport};
use crate::images::Images;

/// Прямоугольники кадра и всё, из чего они собираются.
pub(crate) struct Scene {
    pub(crate) atlas: Atlas,
    pub(crate) look: Appearance,
    // фон текущего кадра с учётом изменений программы
    pub(crate) background: u32,
    pub(crate) quads: Vec<Quad>,
    pub(crate) images: Images,
    pub(crate) overlay: Vec<Quad>,
    // фон кадра: нулевая или одна картинка
    pub(crate) wallpaper: usize,
    /// Где начинаются строки текста и их высота, в пикселях.
    pub(crate) rows: (usize, usize),
}

impl Default for Scene {
    fn default() -> Self {
        let look = Appearance::default();
        Self {
            atlas: Atlas::default(),
            background: look.background,
            look,
            quads: Vec::new(),
            images: Images::default(),
            overlay: Vec::new(),
            wallpaper: 0,
            rows: (0, 32),
        }
    }
}

impl Scene {
    /// Собирает кадр; при переполнении атласа очищает его и собирает заново.
    pub(crate) fn compose(
        &mut self,
        term: &Terminal,
        fonts: &mut FontSystem,
        view: Viewport<'_>,
        window: [f32; 2],
    ) {
        self.build(term, fonts, view, window);
        if self.atlas.full {
            log::warn!("{}", t!("Атлас глифов переполнен — очищаем"));
            self.atlas.clear();
            fonts.clear_glyphs();
            self.build(term, fonts, view, window);
        }
    }

    fn build(
        &mut self,
        term: &Terminal,
        fonts: &mut FontSystem,
        view: Viewport<'_>,
        window: [f32; 2],
    ) {
        let look = self.look.with_overrides(term.color_overrides());
        self.background = look.background;
        let top = (look.padding.1 + look.top) as usize;
        self.rows = (top, fonts.metrics().cell_height as usize);
        let mut builder = Builder {
            fonts,
            atlas: &mut self.atlas,
            quads: &mut self.quads,
            look: &look,
            pictures: &mut self.images,
        };
        builder.build(term, view);
        let wallpaper = builder.wallpaper(window);
        builder.quads = &mut self.overlay;
        builder.overlay(view.rects, view.labels);
        self.wallpaper = usize::from(wallpaper.is_some());
        if let Some(wallpaper) = wallpaper {
            self.images.quads.insert(0, wallpaper);
        }
    }
}

//! Внешний вид кадра: цвета, отступы и обработка RTL.

use std::collections::BTreeMap;
use std::sync::Arc;

use dimaster_grid::{ColorOverrides, Picture};

use crate::scene::palette::Rgb;

/// Как выглядит курсор; доли — от размера ячейки.
#[derive(Debug, Clone, Copy)]
pub struct CursorLook {
    /// Толщина курсора в пикселях; `0` — по метрикам шрифта.
    pub thickness: u32,
    /// Ширина курсора в долях ячейки.
    pub width: f32,
    /// Высота курсора в долях ячейки.
    pub height: f32,
    /// Радиус скругления углов курсора в пикселях.
    pub radius: u32,
    /// Непрозрачность курсора (`0.0..=1.0`).
    pub opacity: f32,
    /// Переопределённый цвет курсора; `None` — из основной темы.
    pub color: Option<Rgb>,
    /// Цвет текста под блочным курсором; `None` — автоматически.
    pub text_color: Option<Rgb>,
    /// Рисовать курсор полым контуром, когда окно не в фокусе.
    pub hollow_unfocused: bool,
    /// Цвет шлейфа при движении курсора; `None` — цвет курсора.
    pub trail_color: Option<Rgb>,
    /// Непрозрачность шлейфа курсора (`0.0..=1.0`).
    pub trail_opacity: f32,
}

impl Default for CursorLook {
    fn default() -> Self {
        Self {
            thickness: 0,
            width: 1.0,
            height: 1.0,
            radius: 0,
            opacity: 1.0,
            color: None,
            text_color: None,
            hollow_unfocused: false,
            trail_color: None,
            trail_opacity: 0.35,
        }
    }
}

/// Задаётся приложением из пользовательского конфига.
#[derive(Debug, Clone)]
pub struct Appearance {
    /// Основной цвет текста по умолчанию.
    pub foreground: Rgb,
    /// Основной цвет фона терминала.
    pub background: Rgb,
    /// Цвет курсора по умолчанию.
    pub cursor: Rgb,
    /// Параметры формы, размеров и прозрачности курсора.
    pub cursor_look: CursorLook,
    /// Цвет фона выделения текста.
    pub selection: Rgb,
    /// Цвет текста внутри выделения; `None` — сохранять исходный.
    pub selection_text: Option<Rgb>,
    /// Цвет жирного текста без своего цвета; `None` — как обычный.
    pub bold: Option<Rgb>,
    /// Базовая 16-цветная ANSI-палитра.
    pub ansi: [Rgb; 16],
    /// Отступы от краёв окна в пикселях: `(горизонталь, вертикаль)`.
    pub padding: (u32, u32),
    /// Включить перестановку двунаправленного текста (RTL).
    pub rtl: bool,
    /// Минимальный контраст текста к фону (1.0 — выкл., до 21.0).
    pub minimum_contrast: f32,
    /// Непрозрачность фона окна (`0.0..=1.0`).
    pub opacity: f32,
    /// Перерисовывать только изменённые области (damage tracking).
    pub damage_enabled: bool,
    /// Смещать пиксели буфера при прокрутке вместо полной перерисовки.
    pub scroll_copy: bool,
    /// Включить плавную прокрутку.
    pub smooth_scroll: bool,
    /// Ограничение частоты кадров (`0` — без ограничения).
    pub fps_limit: u32,
    /// Включить сглаживание при отрисовке глифов.
    pub antialiasing: bool,
    /// Использовать предумноженную альфу при смешивании цветов.
    pub premultiplied_alpha: bool,
    /// Выводить кадр в непрозрачном формате XRGB.
    pub opaque_xrgb: bool,
    /// Кэшировать неизменённые строки и фрагменты кадра.
    pub frame_cache: bool,
    /// Масштабировать изображения по ближайшему соседу (pixelated).
    pub image_nearest: bool,
    /// Рисовать изображения поверх текста.
    pub images_over_text: bool,
    /// Включить лигатуры шрифта.
    pub ligatures: bool,
    /// Рисовать цветные глифы (эмодзи).
    pub color_glyphs: bool,
    /// Непрозрачность полупрозрачных элементов оверлея (`0.0..=1.0`).
    pub translucent_alpha: f32,
    /// Размер стороны текстурного атласа глифов в пикселях.
    pub atlas_size: u32,
    /// Высота своей полосы заголовка в пикселях; `0` — отсутствует.
    pub top: u32,
    /// Фоновая картинка и коэффициент её видимости (`0.0..=1.0`).
    pub wallpaper: Option<(Arc<Picture>, f32)>,
    /// Цвета 256-цветной палитры, переопределённые программой через OSC.
    pub palette: BTreeMap<u8, Rgb>,
}

const DEFAULT_ANSI: [Rgb; 16] = [
    0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de, 0x585b70,
    0xf7aec2, 0xc2ecbf, 0xfcd682, 0xaeccfc, 0xf398da, 0xb1eae1, 0xa6adc8,
];

macro_rules! default_appearance {
    () => {
        Appearance {
            foreground: 0xcdd6f4,
            background: 0x1e1e2e,
            cursor: 0xcba6f7,
            cursor_look: CursorLook::default(),
            selection: 0xf5e0dc,
            selection_text: Some(0x1e1e2e),
            bold: None,
            ansi: DEFAULT_ANSI,
            padding: (25, 20),
            rtl: true,
            minimum_contrast: 1.0,
            opacity: 0.65,
            damage_enabled: true,
            scroll_copy: true,
            smooth_scroll: true,
            fps_limit: 0,
            antialiasing: true,
            premultiplied_alpha: true,
            opaque_xrgb: false,
            frame_cache: true,
            image_nearest: false,
            images_over_text: false,
            ligatures: true,
            color_glyphs: true,
            translucent_alpha: 0.35,
            atlas_size: 2048,
            top: 0,
            wallpaper: None,
            palette: BTreeMap::new(),
        }
    };
}

impl Default for Appearance {
    fn default() -> Self {
        default_appearance!()
    }
}

impl Appearance {
    /// Тема с наложенными поверх изменениями от программы.
    pub(crate) fn with_overrides(&self, overrides: &ColorOverrides) -> Self {
        Self {
            foreground: overrides.foreground.unwrap_or(self.foreground),
            background: overrides.background.unwrap_or(self.background),
            cursor: overrides.cursor.unwrap_or(self.cursor),
            palette: overrides.palette.clone(),
            // OSC 17 и 19 — выделение, OSC 5;0 — жирный текст
            selection: overrides
                .dynamic
                .get(&17)
                .copied()
                .unwrap_or(self.selection),
            selection_text: overrides.dynamic.get(&19).copied().or(self.selection_text),
            bold: overrides.special.get(&0).copied(),
            ..self.clone()
        }
    }
}

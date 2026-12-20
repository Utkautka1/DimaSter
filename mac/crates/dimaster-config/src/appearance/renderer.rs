//! Настройки рендера, управляемые через Lua (`settings/renderer.lua` и `settings/render_*.lua`).

/// Общие настройки активного рендерера.
#[derive(Debug, Clone, PartialEq)]
pub struct RendererConfig {
    /// Активный режим: `"cpu"`, `"gpu"` или `"lua:<имя>"`.
    pub active: String,
    /// Имя пользовательского Lua-модуля из `renderers/<name>.lua`.
    pub custom_renderer: Option<String>,
    /// Ограничение частоты кадров (0 — без ограничения).
    pub fps_limit: u32,
    /// Плавная прокрутка.
    pub smooth_scroll: bool,
    /// Параметры пикселей и смешивания (`settings/render_pixels.lua`).
    pub pixels: RenderPixelsConfig,
    /// Параметры глифов и атласа (`settings/render_glyphs.lua`).
    pub glyphs: RenderGlyphsConfig,
    /// Параметры картинок (`settings/render_images.lua`).
    pub images: RenderImagesConfig,
    /// Параметры повреждённых областей и кэша (`settings/render_damage.lua`).
    pub damage: RenderDamageConfig,
}

impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            active: "cpu".to_owned(),
            custom_renderer: None,
            // коалесинг перерисовки при сплошном потоке; 0 отключает лимит в Lua
            fps_limit: 120,
            smooth_scroll: true,
            pixels: RenderPixelsConfig::default(),
            glyphs: RenderGlyphsConfig::default(),
            images: RenderImagesConfig::default(),
            damage: RenderDamageConfig::default(),
        }
    }
}

impl RendererConfig {
    /// Сбрасывает все переопределения и возвращает стандартный CPU-рендерер.
    pub fn reset_to_default_cpu(&mut self) {
        *self = Self::default();
    }
}

/// Параметры пикселей, альфа-смешивания и цветового формата (`settings/render_pixels.lua`).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderPixelsConfig {
    /// Режим смешивания альфа-канала.
    pub alpha_mode: String,
    /// Формат хранения цвета пикселя.
    pub color_format: String,
    /// Использовать предумноженную альфу.
    pub premultiplied_alpha: bool,
    /// Общая непрозрачность рендера (0.0..=1.0).
    pub opacity: f32,
}

impl Default for RenderPixelsConfig {
    fn default() -> Self {
        Self {
            alpha_mode: "premultiplied".to_owned(),
            color_format: "argb8888".to_owned(),
            premultiplied_alpha: true,
            opacity: 1.0,
        }
    }
}

/// Параметры шрифта, сглаживания и атласа глифов (`settings/render_glyphs.lua`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderGlyphsConfig {
    /// Включить сглаживание глифов.
    pub antialiasing: bool,
    /// Включить отображение лигатур.
    pub ligatures: bool,
    /// Разрешить цветные глифы (эмодзи).
    pub color_glyphs: bool,
    /// Размер стороны текстурного атласа глифов в пикселях.
    pub atlas_size: u32,
}

impl Default for RenderGlyphsConfig {
    fn default() -> Self {
        Self {
            antialiasing: true,
            ligatures: true,
            color_glyphs: true,
            atlas_size: 2048,
        }
    }
}

/// Параметры фильтрации и порядка слоёв изображений (`settings/render_images.lua`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderImagesConfig {
    /// Режим фильтрации при масштабировании изображений.
    pub filtering: String,
    /// Порядок отрисовки изображений относительно текста.
    pub layer_order: String,
}

impl Default for RenderImagesConfig {
    fn default() -> Self {
        Self {
            filtering: "linear".to_owned(),
            layer_order: "under_text".to_owned(),
        }
    }
}

/// Параметры повреждённых областей, прокрутки и кэша (`settings/render_damage.lua`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderDamageConfig {
    /// Перерисовывать только изменённые области.
    pub enabled: bool,
    /// Копировать уже отрисованные строки при прокрутке.
    pub scroll_copy: bool,
    /// Кэшировать последний кадр между обновлениями.
    pub frame_cache: bool,
}

impl Default for RenderDamageConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            scroll_copy: true,
            frame_cache: true,
        }
    }
}

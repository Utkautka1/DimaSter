//! Загрузка Lua-настроек рендера (`settings/renderer.lua`, `settings/render_*.lua`).

use mlua::{Table, Value};

use super::ConfigError;
use crate::renderer::{
    RenderDamageConfig, RenderGlyphsConfig, RenderImagesConfig, RenderPixelsConfig, RendererConfig,
};

type Done = Result<(), ConfigError>;

fn bool_field(t: &Table, key: &str, out: &mut bool) -> Done {
    if let Some(v) = t.get::<Option<bool>>(key)? {
        *out = v;
    }
    Ok(())
}

fn string_field(t: &Table, key: &str, out: &mut String) -> Done {
    if let Some(v) = t.get::<Option<String>>(key)? {
        *out = v;
    }
    Ok(())
}

/// Применяет секции `renderer`, `render_pixels`, `render_glyphs`, `render_images`, `render_damage`.
pub(crate) fn apply(table: &Table, cfg: &mut RendererConfig) -> Done {
    match table.get::<Value>("renderer")? {
        Value::String(s) => {
            cfg.active = s.to_str()?.to_owned();
        }
        Value::Table(t) => apply_renderer(&t, cfg)?,
        _ => {}
    }
    if let Some(t) = table.get::<Option<Table>>("render_pixels")? {
        apply_pixels(&t, &mut cfg.pixels)?;
    }
    if let Some(t) = table.get::<Option<Table>>("render_glyphs")? {
        apply_glyphs(&t, &mut cfg.glyphs)?;
    }
    if let Some(t) = table.get::<Option<Table>>("render_images")? {
        apply_images(&t, &mut cfg.images)?;
    }
    if let Some(t) = table.get::<Option<Table>>("render_damage")? {
        apply_damage(&t, &mut cfg.damage)?;
    }
    Ok(())
}

fn apply_renderer(t: &Table, cfg: &mut RendererConfig) -> Done {
    string_field(t, "active", &mut cfg.active)?;
    if let Some(name) = t.get::<Option<String>>("custom_renderer")? {
        cfg.custom_renderer = if name.is_empty() { None } else { Some(name) };
    }
    if let Some(fps) = t.get::<Option<u32>>("fps_limit")? {
        cfg.fps_limit = fps;
    }
    bool_field(t, "smooth_scroll", &mut cfg.smooth_scroll)
}

fn apply_pixels(t: &Table, cfg: &mut RenderPixelsConfig) -> Done {
    string_field(t, "alpha_mode", &mut cfg.alpha_mode)?;
    string_field(t, "color_format", &mut cfg.color_format)?;
    bool_field(t, "premultiplied_alpha", &mut cfg.premultiplied_alpha)?;
    if let Some(op) = t.get::<Option<f32>>("opacity")? {
        if !(0.0..=1.0).contains(&op) {
            return Err(ConfigError::new("render_pixels.opacity", "0.0..=1.0"));
        }
        cfg.opacity = op;
    }
    Ok(())
}

fn apply_glyphs(t: &Table, cfg: &mut RenderGlyphsConfig) -> Done {
    bool_field(t, "antialiasing", &mut cfg.antialiasing)?;
    bool_field(t, "ligatures", &mut cfg.ligatures)?;
    bool_field(t, "color_glyphs", &mut cfg.color_glyphs)?;
    if let Some(sz) = t.get::<Option<u32>>("atlas_size")? {
        cfg.atlas_size = sz.clamp(256, 8192);
    }
    Ok(())
}

fn apply_images(t: &Table, cfg: &mut RenderImagesConfig) -> Done {
    string_field(t, "filtering", &mut cfg.filtering)?;
    string_field(t, "layer_order", &mut cfg.layer_order)
}

fn apply_damage(t: &Table, cfg: &mut RenderDamageConfig) -> Done {
    bool_field(t, "enabled", &mut cfg.enabled)?;
    bool_field(t, "scroll_copy", &mut cfg.scroll_copy)?;
    bool_field(t, "frame_cache", &mut cfg.frame_cache)
}

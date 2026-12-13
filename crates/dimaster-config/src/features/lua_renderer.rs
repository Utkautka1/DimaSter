//! Загрузчик и исполнитель пользовательских Lua-рендереров (`renderers/*.lua`).

use std::path::Path;

use dimaster_render::{CustomFrameRenderer, FrameBuffer, SceneQuad};
use mlua::{Function, Lua, RegistryKey, Table, UserData, UserDataMethods};

/// Пользовательский рендерер на Lua, реализующий `CustomFrameRenderer`.
pub struct LuaFrameRenderer {
    name: String,
    lua: Lua,
    render_fn: RegistryKey,
}

struct LuaFb<'a>(*mut FrameBuffer<'a>);

impl UserData for LuaFb<'_> {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("width", |_, this, ()| {
            let fb = unsafe { &*this.0 };
            Ok(fb.width())
        });
        methods.add_method("height", |_, this, ()| {
            let fb = unsafe { &*this.0 };
            Ok(fb.height())
        });
        methods.add_method_mut("clear", |_, this, color: u32| {
            let fb = unsafe { &mut *this.0 };
            fb.clear(color);
            Ok(())
        });
        methods.add_method_mut(
            "set_pixel",
            |_, this, (x, y, color): (usize, usize, u32)| {
                let fb = unsafe { &mut *this.0 };
                fb.set_pixel(x, y, color);
                Ok(())
            },
        );
        methods.add_method_mut(
            "fill_rect",
            |_, this, (x, y, w, h, color): (i32, i32, i32, i32, u32)| {
                let fb = unsafe { &mut *this.0 };
                fb.fill_rect(x, y, w, h, color);
                Ok(())
            },
        );
        methods.add_method_mut(
            "blend_rect",
            |_, this, (x, y, w, h, color, alpha): (i32, i32, i32, i32, u32, f32)| {
                let fb = unsafe { &mut *this.0 };
                fb.blend_rect(x, y, w, h, color, alpha);
                Ok(())
            },
        );
        methods.add_method_mut("draw_quad", |_, this, index: usize| {
            let fb = unsafe { &mut *this.0 };
            Ok(fb.draw_quad(index))
        });
        methods.add_method_mut(
            "draw_quad_at",
            |_, this, (index, x, y, color): (usize, f32, f32, Option<u32>)| {
                let fb = unsafe { &mut *this.0 };
                Ok(fb.draw_quad_at(index, x, y, color))
            },
        );
        methods.add_method_mut("draw_all_quads", |_, this, ()| {
            let fb = unsafe { &mut *this.0 };
            fb.draw_all_quads();
            Ok(())
        });
        methods.add_method_mut("draw_images", |_, this, only_wallpaper: Option<bool>| {
            let fb = unsafe { &mut *this.0 };
            fb.draw_images(only_wallpaper.unwrap_or(false));
            Ok(())
        });
        methods.add_method_mut("draw_overlay", |_, this, ()| {
            let fb = unsafe { &mut *this.0 };
            fb.draw_overlay();
            Ok(())
        });
        methods.add_method("atlas_size", |_, this, ()| {
            let fb = unsafe { &*this.0 };
            Ok(fb.atlas_size())
        });
        methods.add_method("atlas_pixel", |_, this, (x, y): (usize, usize)| {
            let fb = unsafe { &*this.0 };
            Ok(fb.atlas_pixel(x, y).map(|(r, g, b, a)| [r, g, b, a]))
        });
        methods.add_method("image_count", |_, this, ()| {
            let fb = unsafe { &*this.0 };
            Ok(fb.image_count())
        });
    }
}

impl LuaFrameRenderer {
    /// Загружает Lua-модуль `renderers/<name>.lua` из `config_dir`.
    pub fn load(config_dir: &Path, name: &str) -> Result<Self, String> {
        let path = config_dir.join("renderers").join(format!("{name}.lua"));
        let source = std::fs::read_to_string(&path)
            .map_err(|e| format!("не удалось прочитать {}: {e}", path.display()))?;
        Self::from_source(name, &source)
    }

    /// Создаёт рендерер из исходного кода Lua-модуля.
    pub fn from_source(name: &str, source: &str) -> Result<Self, String> {
        let lua = Lua::new();
        let module: Table = lua
            .load(source)
            .set_name(name)
            .eval()
            .map_err(|e| format!("ошибка загрузки Lua-рендерера '{name}': {e}"))?;
        let func: Function = module
            .get("render")
            .map_err(|e| format!("в рендерере '{name}' не найдена функция render: {e}"))?;
        let render_fn = lua
            .create_registry_value(func)
            .map_err(|e| format!("не удалось сохранить функцию render: {e}"))?;
        Ok(Self {
            name: name.to_owned(),
            lua,
            render_fn,
        })
    }
}

impl CustomFrameRenderer for LuaFrameRenderer {
    fn name(&self) -> &str {
        &self.name
    }

    fn render(
        &mut self,
        fb: &mut FrameBuffer<'_>,
        background: u32,
        quads: &[SceneQuad],
    ) -> Result<(), String> {
        let func: Function = self
            .lua
            .registry_value(&self.render_fn)
            .map_err(|e| e.to_string())?;
        let ptr: *mut FrameBuffer<'_> = fb;
        let lua_quads = self
            .lua
            .create_table_with_capacity(quads.len(), 0)
            .map_err(|e| e.to_string())?;
        for (i, q) in quads.iter().enumerate() {
            let t = self
                .lua
                .create_table_with_capacity(0, 6)
                .map_err(|e| e.to_string())?;
            t.set("x", q.x).map_err(|e| e.to_string())?;
            t.set("y", q.y).map_err(|e| e.to_string())?;
            t.set("w", q.w).map_err(|e| e.to_string())?;
            t.set("h", q.h).map_err(|e| e.to_string())?;
            t.set("color", q.color).map_err(|e| e.to_string())?;
            t.set("solid", q.is_solid).map_err(|e| e.to_string())?;
            lua_quads.set(i + 1, t).map_err(|e| e.to_string())?;
        }
        self.lua
            .scope(|scope| {
                let ud = scope.create_userdata(LuaFb(ptr))?;
                func.call::<()>((ud, background, lua_quads))
            })
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_valid_lua_renderer_and_rejects_broken() {
        let ok = LuaFrameRenderer::from_source(
            "test_ok",
            "local M = {}\nfunction M.render(fb, bg, quads) fb:clear(bg) end\nreturn M",
        );
        assert!(ok.is_ok());
        let bad = LuaFrameRenderer::from_source("test_bad", "return {}");
        assert!(bad.is_err());
    }

    #[test]
    fn executes_lua_renderer_with_framebuffer_and_quads_and_reports_runtime_errors() {
        use dimaster_render::frame::Quad;
        use dimaster_render::raster::{Canvas, Texture};

        let mut lua_r = LuaFrameRenderer::from_source(
            "paint_test",
            r#"
            local M = {}
            function M.render(fb, bg, quads)
              fb:clear(bg)
              assert(#quads == 1)
              assert(quads[1].solid == true)
              fb:draw_all_quads()
              fb:fill_rect(0, 0, 2, 2, 0xff00ff00)
              fb:blend_rect(2, 0, 2, 2, 0x000000ff, 0.5)
              local w, h = fb:atlas_size()
              assert(w == 4 and h == 4)
              assert(fb:image_count() == 0)
            end
            return M
            "#,
        )
        .unwrap();

        let mut pixels = vec![0u32; 8 * 8];
        let atlas_data = vec![255u8; 4 * 4 * 4];
        let atlas = Texture {
            data: &atlas_data,
            width: 4,
            height: 4,
        };
        let quads = [Quad::solid([4.0, 4.0], [2.0, 2.0], 0x00ff_0000)];
        let scene_quads = [SceneQuad {
            x: 4.0,
            y: 4.0,
            w: 2.0,
            h: 2.0,
            color: 0x00ff_0000,
            is_solid: true,
        }];
        let canvas = Canvas {
            pixels: &mut pixels,
            width: 8,
            height: 8,
            clip: 0..8,
        };
        let mut fb = FrameBuffer::from_parts(canvas, atlas, &quads);
        lua_r.render(&mut fb, 0xff10_1010, &scene_quads).unwrap();
        assert_eq!(pixels[0], 0xff00_ff00);
        assert_eq!(pixels[4 * 8 + 4], 0xffff_0000);

        let mut broken = LuaFrameRenderer::from_source(
            "broken_runtime",
            "local M = {} function M.render(fb, bg) fb:clear(bg); error('boom') end return M",
        )
        .unwrap();
        let canvas2 = Canvas {
            pixels: &mut pixels,
            width: 8,
            height: 8,
            clip: 0..8,
        };
        let mut fb2 = FrameBuffer::from_parts(canvas2, atlas, &quads);
        assert!(broken.render(&mut fb2, 0xff22_2222, &scene_quads).is_err());
    }
}

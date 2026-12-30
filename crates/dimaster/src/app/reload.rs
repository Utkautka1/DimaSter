//! Применение настроек к открытому окну.

use dimaster_config::{Config, Decorations};
use dimaster_i18n::t;
use dimaster_i18n::tr;

use dimaster_grid::SmartOptions;

use crate::app::view::View;
use crate::storage::settings;

fn read_wgsl(spec: Option<&String>) -> Result<Option<String>, String> {
    let Some(spec) = spec else {
        return Ok(None);
    };
    if spec.contains('\n') || spec.contains("@fragment") {
        return Ok(Some(spec.clone()));
    }
    std::fs::read_to_string(spec)
        .map(Some)
        .map_err(|e| format!("{spec}: {e}"))
}

// редактор мог только что обрезать файл и ещё не дописать его
fn being_written() -> bool {
    settings::config_path()
        .and_then(|p| std::fs::metadata(p).ok())
        .is_some_and(|m| m.len() == 0)
}

impl View {
    /// Перечитывает конфиг. При ошибке остаются прежние настройки.
    pub(crate) fn reload(&mut self) {
        if being_written() {
            return;
        }
        match settings::read_with(&self.hooks.overrides) {
            Ok(config) => {
                self.look.refresh();
                // новые настройки отменяют презентацию
                self.normal_config = None;
                self.config_error = false;
                if config != self.config {
                    log::info!("{}", t!("Конфиг перечитан"));
                    self.apply(config);
                } else {
                    self.sync_unchanged();
                }
                self.apply_style_bar();
                self.announce_reload(None);
                self.emit("reload", "");
            }
            Err(e) => {
                log::error!("{}", t!("Ошибка конфига: {error}", error = e));
                self.config_error = true;
                self.announce_reload(Some(&e));
            }
        }
        self.update_title();
    }

    fn sync_unchanged(&mut self) {
        // цвета те же, а файл приглашения или .wgsl мог переписать редактор
        self.sync_outside();
        if self.config.window.shader.is_some() || self.config.window.shader_bg.is_some() {
            self.apply_shaders();
        }
    }

    pub(crate) fn apply(&mut self, config: Config) {
        let prev = self.config.clone();
        settings::set_language(&config);
        crate::storage::config_watch::tune(&config.editing);
        self.config = config;
        crate::storage::theme_export::export(&self.config);
        self.sync_fonts(&prev);
        self.apply_to_terminal();
        self.apply_shaders();
        let size = self.window.inner_size();
        self.resize(size.width, size.height);
    }

    pub(crate) fn apply_shaders(&mut self) {
        let win = &self.config.window;
        let loaded = read_wgsl(win.shader.as_ref())
            .and_then(|post| read_wgsl(win.shader_bg.as_ref()).map(|bg| (post, bg)));
        let res = loaded.and_then(|(post, bg)| {
            self.renderer
                .set_shaders(post.as_deref(), bg.as_deref(), win.shader_animate)
        });
        if let Err(err) = res {
            log::warn!("WGSL: {err}");
            let dur = std::time::Duration::from_millis(u64::from(self.config.ui.notice.duration));
            self.notice.show(format!("WGSL: {err}"), dur);
        }
    }

    fn sync_fonts(&mut self, prev: &Config) {
        self.sync_font_family(prev);
        self.sync_font_style(prev);
        self.sync_renderer(prev);
    }

    fn sync_font_family(&mut self, prev: &Config) {
        let now = (
            &self.config.font_family,
            &self.config.font_dirs,
            self.config.font_size,
        );
        let was = (&prev.font_family, &prev.font_dirs, prev.font_size);
        if now != was || self.config.font_styles != prev.font_styles {
            self.zoom = 0.0;
            self.rebuild_fonts();
        }
    }

    fn sync_font_style(&mut self, prev: &Config) {
        let lig = self.config.ligatures && self.config.renderer.glyphs.ligatures;
        let old_lig = prev.ligatures && prev.renderer.glyphs.ligatures;
        let now = (&self.config.line_height, lig, &self.config.font_features);
        if now != (&prev.line_height, old_lig, &prev.font_features) {
            self.fonts.set_style(self.config.line_height, lig);
            self.fonts.set_features(&self.config.font_features);
            self.renderer.reset_glyphs();
        }
    }

    fn sync_renderer(&mut self, prev: &Config) {
        if self.config.renderer == prev.renderer {
            return;
        }
        let name = self.config.renderer.custom_renderer.clone().or_else(|| {
            self.config
                .renderer
                .active
                .strip_prefix("lua:")
                .map(str::to_owned)
        });
        self.reload_custom_renderer(name);
    }

    fn reload_custom_renderer(&mut self, name: Option<String>) {
        match (name.as_deref(), dimaster_config::config_dir()) {
            (Some(name), Some(dir)) => match dimaster_config::LuaFrameRenderer::load(&dir, name) {
                Ok(renderer) => self.renderer.set_custom_renderer(Some(Box::new(renderer))),
                Err(error) => {
                    log::error!("Не удалось загрузить Lua-рендерер '{name}': {error}");
                    self.renderer.set_custom_renderer(None);
                }
            },
            _ => self.renderer.set_custom_renderer(None),
        }
    }

    // что окно помнит о командах; свои алиасы не подсвечиваются как несуществующие
    fn apply_command_memory(&mut self) {
        let native = &self.config.native;
        let own = native.aliases.iter().chain(&native.abbreviations);
        self.syntax.own = own.map(|a| a.0.clone()).collect();
        let tuning = &self.config.tuning;
        self.term
            .set_command_limits(tuning.memory_commands, tuning.memory_lines);
    }

    pub(crate) fn apply_to_terminal(&mut self) {
        let cell_height = self.fonts.metrics().cell_height;
        let mut look = settings::appearance(&self.config, cell_height);
        // бар сверху сдвигает сетку вниз вместе с рамкой
        look.top = self.content_top();
        look.wallpaper = self.wallpaper();
        self.animator.look = self.config.cursor_look;
        self.sync_outside();
        self.renderer.set_appearance(look);
        self.term
            .set_default_colors(settings::default_colors(&self.config));
        self.term
            .set_default_cursor(settings::cursor_shape(self.config.cursor));
        let policy = self.policy();
        self.term.set_policy(policy);
        self.term.set_history_limit(self.config.scrollback);
        self.term.set_images_scroll(self.config.images_scroll);
        self.term.set_clip_unwrapped(self.config.clip_unwrapped);
        self.apply_command_memory();
        let smart = &self.config.smart;
        self.term.set_smart_options(SmartOptions {
            ok: smart.ok.clone(),
            empty: smart.empty.clone(),
            errors: smart.errors,
            search_tools: smart.search_tools.clone(),
            reset_on_prompt: smart.reset_on_prompt,
        });
    }

    // то, что живёт вне сетки: рамка композитора и файл приглашения
    fn sync_outside(&self) {
        let window = &self.config.window;
        self.window
            .set_decorations(window.frame() == Decorations::System);
        self.window.set_blur(window.blur);
        let template = self.look.style.as_ref().map(|s| s.style.prompt());
        crate::assist::prompt::sync(&self.config, self.look.painted, template);
    }

    fn rebuild_fonts(&mut self) {
        match settings::fonts(&self.config, self.window.scale_factor()) {
            Ok(fonts) => {
                self.fonts = fonts;
                self.renderer.reset_glyphs();
            }
            Err(e) => log::error!("{e}"),
        }
    }

    /// `step` в пунктах; `None` — вернуть кегль из конфига.
    pub(crate) fn zoom_font(&mut self, step: Option<f32>) {
        let base = self.config.font_size;
        // первый шаг идёт от видимого размера, а не от заданного в настройках
        let from = match self.zoom == 0.0 {
            true => self.shown_points - base,
            false => self.zoom,
        };
        self.zoom = step.map_or(0.0, |s| (from + s).clamp(6.0 - base, 72.0 - base));
        self.rescale(self.window.scale_factor());
    }

    pub(crate) fn rescale(&mut self, scale: f64) {
        let points = self.config.font_size + self.zoom;
        let px = settings::font_pixels(points, scale);
        log::debug!("rescale: scale={scale:.3}, font={px:.2}px");
        self.fonts.set_size(px);
        // высота своей рамки зависит от размера ячейки
        self.apply_to_terminal();
        self.renderer.reset_glyphs();
        let size = self.window.inner_size();
        self.resize(size.width, size.height);
    }

    // своя полоса берёт текст отсюда: `Window::title` на Linux пуст
    pub(crate) fn title_text(&self) -> String {
        match self.term.title() {
            _ if self.config_error => tr("DimaSter — ошибка в init.lua"),
            "" => "DimaSter".to_owned(),
            title => title.to_owned(),
        }
    }

    /// Сброс состояния после программы, которая не прибралась за собой.
    pub(crate) fn reset_terminal(&mut self) {
        let smart = &self.config.smart;
        self.term.reset_state(smart.reset_leave_alternate);
        let notice = tr(&smart.ui.reset_notice);
        if !notice.is_empty() {
            self.notify(notice);
        }
        self.window.request_redraw();
    }

    pub(crate) fn update_title(&self) {
        self.window.set_title(&self.title_text());
    }
}

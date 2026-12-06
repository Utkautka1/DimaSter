//! Плашки о применении настроек и о перепривязке.

use std::time::{Duration, Instant};

use dimaster_i18n::tr;

use crate::ui::overlay::fill;
use crate::app::view::View;

impl View {
    /// Показывает текст на `editing.notice_ms`.
    pub(crate) fn notify(&mut self, text: String) {
        let duration = Duration::from_millis(self.config.editing.notice_ms);
        self.notice.show(text, duration);
        self.window.request_redraw();
    }

    /// После перечитывания: «применено» или первая строка ошибки. Чужую
    /// плашку (например, о перепривязке) не затирает.
    pub(crate) fn announce_reload(&mut self, error: Option<&str>) {
        let editing = &self.config.editing;
        if !editing.reload_notice || self.notice.expires(Instant::now()).is_some() {
            return;
        }
        let text = match error {
            None => tr(editing.label("reloaded")),
            Some(error) => {
                let first = error.lines().next().unwrap_or_default();
                fill(&tr(editing.label("reload_error")), &[("error", first)])
            }
        };
        self.notify(text);
    }
}

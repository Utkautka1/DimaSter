//! Подсказка на время ожидания нового сочетания.

use dimaster_i18n::tr;

use crate::modes::Mode;
use crate::overlay::{Drawn, fill};
use crate::view::View;

impl View {
    pub(crate) fn rebind_panel(&self) -> Drawn {
        let Mode::Rebind(name) = &self.mode else {
            return Drawn::default();
        };
        let title = self.action_title(name);
        let text = fill(
            &tr(self.config.editing.label("capture")),
            &[("action", &title)],
        );
        let width = self.window.inner_size().width / self.fonts.metrics().cell_width;
        let columns = (text.chars().count() + 4).min(width as usize);
        let at = self.centered_panel(columns, 1);
        self.panel(at, columns, &[(format!(" {text}"), false)])
    }
}

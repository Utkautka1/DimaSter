//! Неудачная команда видна сразу: полоса у левого края напротив её строк, а
//! по `explain_exit` — расшифровка кода выхода.

use dimaster_grid::describe_exit;
use dimaster_i18n::tr;
use dimaster_render::Rect;

use crate::ui::overlay::fill;
use crate::app::view::View;

impl View {
    /// Полосы для видимых строк неудачных команд, подряд идущие строки склеены.
    pub(crate) fn error_block_rects(&self) -> Vec<Rect> {
        let smart = &self.config.smart;
        if !smart.ui.error_block || self.term.is_alternate() {
            return Vec::new();
        }
        let first = self.term.visible_line(self.scroll);
        let last = first + self.term.screen().rows().len() as u64;
        let color = smart
            .ui
            .error_block_color
            .unwrap_or(self.config.theme.ansi[1]);
        let (cell, top) = (
            u64::from(self.fonts.metrics().cell_height),
            self.content_top(),
        );
        let blocks = self.term.failed_blocks();
        let visible = blocks.iter().filter(|b| b.end > first && b.start < last);
        visible
            .map(|b| {
                let (from, to) = (b.start.max(first), b.end.min(last));
                let y = top + self.config.padding.1 + ((from - first) * cell) as u32;
                let size = (smart.ui.error_block_width, ((to - from) * cell) as u32);
                self.plain_rect(1, y, size, color)
            })
            .collect()
    }

    /// Плашка с расшифровкой кода последней неудачной команды.
    pub(crate) fn explain_exit(&mut self) {
        let smart = &self.config.smart;
        let failed = self.term.commands().rev().find(|c| c.exit != 0);
        let text = match failed {
            Some(done) => fill(
                &tr(&smart.ui.explain_text),
                &[
                    ("command", &done.command),
                    ("code", &done.exit.to_string()),
                    ("reason", &describe_exit(done.exit)),
                ],
            ),
            None => tr(&smart.ui.explain_empty),
        };
        self.notify(text);
    }
}

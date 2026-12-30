//! Команда, набранная руками (или вызванная из истории), проверяется по тем
//! же правилам `paste_guard` при `Enter`: подтверждение до выполнения.

use crate::app::view::View;
use crate::modes::{Mode, paste::PasteConfirm};

impl View {
    /// `true` — `Enter` перехвачен: показано подтверждение, строка не отправлена.
    pub(crate) fn guard_submit(&mut self) -> bool {
        let guard = &self.config.paste_guard;
        let at_prompt = matches!(self.mode, Mode::Normal)
            && !self.term.is_alternate()
            && self.term.input_start().is_some();
        if !(guard.enabled && guard.check_typed && at_prompt) {
            return false;
        }
        let Some(line) = crate::assist::syntax::input_text_at_end(&self.term) else {
            return false;
        };
        let hits = crate::input::paste_guard::dangers_with_dimash(&line, guard);
        if hits.is_empty() {
            return false;
        }
        let (reasons, strict) = crate::input::paste_guard::verdict(&hits);
        let reason = reasons.join(", ");
        self.mode = Mode::Paste(PasteConfirm {
            text: line,
            reason,
            strict,
            submit: true,
        });
        self.window.request_redraw();
        true
    }
}

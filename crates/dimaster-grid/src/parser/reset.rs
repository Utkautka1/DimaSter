//! Сброс состояния после программы, которая не прибралась за собой: цвета,
//! курсор, мышь, клавиатурный протокол. Содержимое экрана и история остаются.

use crate::terminal::{State, Terminal};

impl State {
    /// DECSTR: режимы и оформление по умолчанию, экран не очищается.
    pub(crate) fn soft_reset(&mut self) {
        self.modes.insert = false;
        self.modes.origin = false;
        self.modes.autowrap = true;
        self.modes.cursor_visible = true;
        self.modes.app_cursor = false;
        self.modes.app_keypad = false;
        self.cursor.style = crate::Style::default();
        self.cursor.charsets = Default::default();
        self.cursor.pending_wrap = false;
        self.screen.top = 0;
        self.screen.bottom = self.screen.rows.len() - 1;
        self.screen.reset_margins();
        self.saved = Default::default();
    }

    /// Режимы, которые программа могла оставить включёнными. `bracketed paste`
    /// возвращается к тому, что выставил shell, когда ждал ввод.
    pub(crate) fn reset_program_modes(&mut self) {
        self.soft_reset();
        self.modes.mouse = 0;
        self.modes.sgr_mouse = false;
        self.modes.focus_events = false;
        self.modes.synchronized = false;
        self.modes.margins = false;
        self.modes.shift_escape = false;
        self.modes.bracketed_paste = self.shell_bracketed;
        self.keyboard.clear();
    }
}

impl Terminal {
    /// Ручной сброс: режимы программы и форма курсора по умолчанию; с
    /// `leave_alternate` ещё и возврат с альтернативного экрана.
    pub fn reset_state(&mut self, leave_alternate: bool) {
        if leave_alternate && self.state.alternate {
            self.state.set_alternate(false);
        }
        self.state.reset_program_modes();
        // форма из настроек, а не встроенная: иначе курсор менялся бы при сбросе
        self.state.modes.cursor_shape = self.state.default_cursor;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Size;

    #[test]
    fn restores_what_a_crashed_program_left_behind() {
        let mut term = Terminal::new(Size { rows: 4, cols: 20 });
        term.advance(b"\x1b[?1049h\x1b[?1000h\x1b[?1006h\x1b[?25l\x1b[31m\x1b[5 q\x1b[>1u");
        assert!(term.is_alternate() && term.modes().mouse == 1000);
        term.reset_state(true);
        let modes = term.modes();
        assert!(!term.is_alternate());
        assert_eq!(
            (modes.mouse, modes.sgr_mouse, modes.cursor_visible),
            (0, false, true)
        );
        assert_eq!(term.keyboard_flags(), 0);
        assert_eq!(modes.cursor_shape, crate::CursorShape::Block);
    }

    #[test]
    fn reset_keeps_the_configured_cursor_and_the_shells_bracketed_paste() {
        let mut term = Terminal::new(Size { rows: 4, cols: 20 });
        term.set_default_cursor(crate::CursorShape::Bar);
        // shell включил bracketed paste и ждёт ввод
        term.advance(b"\x1b[?2004h\x1b]133;B\x07");
        // программа поменяла форму курсора и выключила bracketed paste
        term.advance(b"\x1b[2 q\x1b[?2004l");
        term.reset_state(true);
        assert_eq!(term.modes().cursor_shape, crate::CursorShape::Bar);
        assert!(term.modes().bracketed_paste);
    }

    #[test]
    fn the_prompt_mark_resets_modes_only_when_asked() {
        let mut term = Terminal::new(Size { rows: 4, cols: 20 });
        term.advance(b"\x1b[?1000h\x1b]133;A\x07");
        assert_eq!(term.modes().mouse, 1000);
        term.set_smart_options(crate::SmartOptions {
            reset_on_prompt: true,
            ..Default::default()
        });
        term.advance(b"\x1b]133;A\x07");
        assert_eq!(term.modes().mouse, 0);
    }

    #[test]
    fn full_reset_keeps_evicted_counter_and_smart_options() {
        let mut term = Terminal::new(Size { rows: 2, cols: 10 });
        term.set_smart_options(crate::SmartOptions {
            reset_on_prompt: true,
            ..Default::default()
        });
        term.state.screen.evicted = 7;
        term.advance(b"\x1bc\x1b[?1000h\x1b]133;A\x07");
        assert_eq!(term.state.screen.evicted, 7);
        assert_eq!(term.modes().mouse, 0);
    }
}

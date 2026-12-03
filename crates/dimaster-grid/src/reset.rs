//! Сброс состояния после программы, которая не прибралась за собой: цвета,
//! курсор, мышь, клавиатурный протокол. Содержимое экрана и история остаются.

use crate::modes::Modes;
use crate::terminal::{State, Terminal};

impl State {
    /// Режимы, которые программа могла оставить включёнными. `bracketed paste`
    /// не трогается: его включает сам shell на каждом приглашении.
    pub(crate) fn reset_program_modes(&mut self) {
        self.soft_reset();
        self.modes.mouse = 0;
        self.modes.sgr_mouse = false;
        self.modes.focus_events = false;
        self.modes.synchronized = false;
        self.modes.margins = false;
        self.modes.shift_escape = false;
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
        self.state.modes.cursor_shape = Modes::default().cursor_shape;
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
        assert_eq!(modes.cursor_shape, Modes::default().cursor_shape);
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
}

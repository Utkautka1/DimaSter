//! Переключаемые режимы терминала (SM/RM и DECSET/DECRST).

use dimaster_i18n::t;

/// Форма курсора (DECSCUSR).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CursorShape {
    /// Прямоугольный блок на всю ячейку.
    #[default]
    Block,
    /// Горизонтальное подчёркивание внизу ячейки.
    Underline,
    /// Вертикальная черта у левого края ячейки.
    Bar,
}

/// Состояние режимов, влияющих на печать и на будущий ввод.
#[derive(Debug, Clone, Copy)]
pub struct Modes {
    /// Автоматический перенос строки на правом крае (DECAWM).
    pub autowrap: bool,
    /// Режим начала координат внутри области прокрутки (DECOM).
    pub origin: bool,
    /// Режим вставки символов со сдвигом строки вправо (IRM).
    pub insert: bool,
    /// Видимость курсора (DECTCEM).
    pub cursor_visible: bool,
    /// Режим клавиш управления курсором приложения (DECCKM).
    pub app_cursor: bool,
    /// Режим цифровой клавиатуры приложения (DECKPAM).
    pub app_keypad: bool,
    /// Скобочная вставка текста (режим 2004).
    pub bracketed_paste: bool,
    /// Отправка событий получения и потери фокуса (режим 1004).
    pub focus_events: bool,
    /// 0 — мышь выключена, иначе номер режима (1000, 1002, 1003).
    pub mouse: u16,
    /// Расширенный формат координат мыши SGR (режим 1006).
    pub sgr_mouse: bool,
    /// Программа просит не показывать кадр, пока не дорисует (режим 2026).
    pub synchronized: bool,
    /// Текущая форма курсора.
    pub cursor_shape: CursorShape,
    /// DECLRMM (режим 69): `CSI s` задаёт боковые поля.
    pub margins: bool,
    /// XTSHIFTESCAPE: программа хочет получать Shift с мышью.
    pub shift_escape: bool,
}

impl Default for Modes {
    fn default() -> Self {
        Self {
            autowrap: true,
            origin: false,
            insert: false,
            cursor_visible: true,
            app_cursor: false,
            app_keypad: false,
            bracketed_paste: false,
            focus_events: false,
            mouse: 0,
            sgr_mouse: false,
            synchronized: false,
            cursor_shape: CursorShape::Block,
            margins: false,
            shift_escape: false,
        }
    }
}

impl Modes {
    /// Текущее значение режима; `None` — режим не поддерживается.
    pub(crate) fn private(&self, mode: u16) -> Option<bool> {
        Some(match mode {
            1 => self.app_cursor,
            7 => self.autowrap,
            69 => self.margins,
            25 => self.cursor_visible,
            1000 | 1002 | 1003 => self.mouse == mode,
            1004 => self.focus_events,
            1006 => self.sgr_mouse,
            2004 => self.bracketed_paste,
            2026 => self.synchronized,
            _ => return None,
        })
    }

    /// DECSCUSR: нечётные и чётные значения различаются только миганием.
    pub(crate) fn set_cursor_shape(&mut self, style: u16) {
        self.cursor_shape = match style {
            3 | 4 => CursorShape::Underline,
            5 | 6 => CursorShape::Bar,
            _ => CursorShape::Block,
        };
    }

    /// Простые DEC-режимы; режимы с побочными эффектами обрабатывает `Terminal`.
    pub(crate) fn set_private(&mut self, mode: u16, on: bool) {
        match mode {
            1 => self.app_cursor = on,
            7 => self.autowrap = on,
            25 => self.cursor_visible = on,
            1000 | 1002 | 1003 => self.mouse = if on { mode } else { 0 },
            1004 => self.focus_events = on,
            1006 => self.sgr_mouse = on,
            2004 => self.bracketed_paste = on,
            2026 => self.synchronized = on,
            _ => log::debug!(
                "{}",
                t!(
                    "неподдерживаемый DEC-режим {mode}={on}",
                    mode = mode,
                    on = on
                )
            ),
        }
    }
}

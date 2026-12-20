//! Связывает команды парсера с операциями над экраном.

use dimaster_i18n::t;
use dimaster_vt::{Perform, Sequence};

use crate::terminal::{Size, State};
use crate::{Cell, sgr};

impl Perform for State {
    fn paused(&self) -> bool {
        self.deferred.is_some()
    }

    fn print(&mut self, ch: char) {
        self.put(ch);
    }

    fn print_ascii(&mut self, run: &[u8]) {
        self.put_ascii(run);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            0x07 => self.bells = self.bells.wrapping_add(1),
            0x08 => self.set_col(self.cursor.col.saturating_sub(1).max(self.left_edge())),
            b'\t' => self.tab(1, true),
            b'\n' | 0x0B | 0x0C => self.line_feed(),
            b'\r' => self.carriage_return(),
            // SO и SI переключают наборы G1/G0
            0x0E => self.cursor.charsets.active = 1,
            0x0F => self.cursor.charsets.active = 0,
            _ => {}
        }
    }

    fn esc(&mut self, seq: Sequence<'_>) {
        match (seq.intermediates, seq.action) {
            ([slot @ (b'(' | b')')], set) => {
                self.cursor.charsets.graphics[usize::from(*slot == b')')] = set == b'0';
            }
            ([b'#'], b'8') => self.alignment_test(),
            ([], action) => self.plain_esc(action),
            _ => log::debug!(
                "{}",
                t!("неизвестный ESC: {seq}", seq = format!("{:?}", seq))
            ),
        }
    }

    fn csi(&mut self, seq: Sequence<'_>) {
        match (seq.intermediates, seq.action) {
            ([], _) => self.standard_csi(&seq),
            ([prefix @ (b'>' | b'<' | b'=' | b'?')], b'u') => self.keyboard_csi(*prefix, &seq),
            ([b'?'], _) => self.private_csi(&seq),
            // вторичный DA: объявляем себя VT220-совместимым
            ([b'>'], b'c') => self.reply.extend_from_slice(b"\x1b[>1;10;0c"),
            ([b'>'], b'q') => self.report_version(),
            ([b' '], b'q') => self.cursor_style(seq.params.get_or(0, 0)),
            // XTSHIFTESCAPE: 1 — Shift с мышью достаётся программе
            ([b'>'], b's') => self.modes.shift_escape = seq.params.get_or(0, 0) == 1,
            ([b'?', b'$'], b'p') => self.report_mode(&seq),
            ([b'!'], b'p') => self.soft_reset(),
            _ => log::debug!(
                "{}",
                t!("неизвестный CSI: {seq}", seq = format!("{:?}", seq))
            ),
        }
    }

    fn apc(&mut self, data: &[u8]) {
        self.handle_apc(data);
    }

    fn dcs(&mut self, seq: Sequence<'_>, data: &[u8]) {
        match (seq.intermediates, seq.action) {
            ([], b'q') => self.sixel(data),
            ([], b't') if data.starts_with(b"mux;") => self.tmux_passthrough(&data[4..]),
            ([b'$'], b'q') => self.setting_report(data),
            ([b'+'], b'q') => self.capability_report(data),
            _ => log::debug!(
                "{}",
                t!("неподдерживаемый DCS: {seq}", seq = format!("{:?}", seq))
            ),
        }
    }

    fn osc(&mut self, data: &[u8]) {
        self.handle_osc(data);
    }
}

impl State {
    // tmux удваивает ESC внутри `DCS tmux; ... ST` — разворачиваем и парсим
    fn tmux_passthrough(&mut self, data: &[u8]) {
        let mut unwrapped = Vec::with_capacity(data.len());
        let mut i = 0;
        while i < data.len() {
            unwrapped.push(data[i]);
            if data[i] == 0x1b && data.get(i + 1) == Some(&0x1b) {
                i += 2;
            } else {
                i += 1;
            }
        }
        if let Some(apc) = unwrapped
            .strip_prefix(b"\x1b_")
            .and_then(|s| s.strip_suffix(b"\x1b\\"))
        {
            self.handle_apc(apc);
        }
    }

    // 0 означает «как настроил пользователь»
    fn cursor_style(&mut self, style: u16) {
        match style {
            _ if !self.policy.cursor_shape => {}
            0 => self.modes.cursor_shape = self.default_cursor,
            _ => self.modes.set_cursor_shape(style),
        }
    }

    fn plain_esc(&mut self, action: u8) {
        match action {
            b'7' => self.save_cursor(),
            b'8' => self.restore_cursor(),
            b'D' => self.line_feed(),
            b'E' => {
                self.carriage_return();
                self.line_feed();
            }
            b'H' => self.tabs[self.cursor.col] = true,
            b'M' => self.reverse_line_feed(),
            b'c' => self.reset(),
            b'=' => self.modes.app_keypad = true,
            b'>' => self.modes.app_keypad = false,
            _ => log::debug!(
                "{}",
                t!("неизвестный ESC {action}", action = format!("{action:#x}"))
            ),
        }
    }

    // RIS сбрасывает всё, кроме накопленной истории
    fn reset(&mut self) {
        let size = Size {
            rows: self.screen.rows.len(),
            cols: self.screen.cols(),
        };
        self.set_alternate(false);
        let old = std::mem::replace(self, Self::new(size));
        self.keep_from(old);
    }

    // настройки окна, политика безопасности, неотправленные ответы и история переживают сброс
    fn keep_from(&mut self, old: Self) {
        (self.cell_pixels, self.colors) = (old.cell_pixels, old.colors);
        self.default_cursor = old.default_cursor;
        self.modes.cursor_shape = old.default_cursor;
        self.tab_width = old.tab_width;
        self.tabs = crate::terminal::default_tabs(self.screen.cols(), self.tab_width);
        self.word_chars = old.word_chars;
        self.notification_title = old.notification_title;
        self.policy = old.policy;
        self.screen.limit = old.screen.limit;
        self.screen.keep_images = old.screen.keep_images;
        self.screen.clip_unwrapped = old.screen.clip_unwrapped;
        self.screen.evicted = old.screen.evicted;
        self.screen.history = old.screen.history;
        self.commands.options = old.commands.options;
        self.commands.limits = old.commands.limits;
        // serial должен оставаться монотонным, пока старые картинки лежат в history
        self.graphics.keep_serial(old.graphics.serial());
        // ячейки истории хранят номера: без прежней таблицы они сменят адрес
        self.links = old.links;
        self.reply = old.reply;
    }

    // DECALN: vttest проверяет им геометрию экрана
    fn alignment_test(&mut self) {
        let cell = Cell::new('E', Default::default());
        self.screen.rows.iter_mut().for_each(|r| r.cells.fill(cell));
    }

    fn standard_csi(&mut self, seq: &Sequence<'_>) {
        let n = usize::from(seq.params.get_or(0, 1));
        match seq.action {
            b'A'..=b'H' | b'a' | b'd' | b'e' | b'f' | b'`' => self.cursor_csi(seq, n),
            b'J' | b'K' | b'L' | b'M' | b'P' | b'S' | b'T' | b'X' | b'@' | b'b' => {
                self.edit_csi(seq, n);
            }
            b'm' => sgr::apply(&mut self.cursor.style, seq.params),
            _ => self.control_csi(seq, n),
        }
    }

    fn cursor_csi(&mut self, seq: &Sequence<'_>, n: usize) {
        let delta = n as isize;
        match seq.action {
            b'A' => self.move_vertical(-delta),
            b'B' | b'e' => self.move_vertical(delta),
            b'C' | b'a' => self.set_col((self.cursor.col + n).min(self.right_edge())),
            b'D' => self.set_col(self.cursor.col.saturating_sub(n).max(self.left_edge())),
            b'E' | b'F' => {
                self.move_vertical(if seq.action == b'E' { delta } else { -delta });
                self.carriage_return();
            }
            b'G' | b'`' => {
                let (left, right) = if self.modes.origin {
                    (self.screen.left, self.screen.right)
                } else {
                    (0, self.screen.cols() - 1)
                };
                self.set_col((left + n - 1).min(right));
            }
            b'H' | b'f' => self.goto(n - 1, usize::from(seq.params.get_or(1, 1)) - 1),
            b'd' => self.set_row(n - 1),
            _ => {}
        }
    }

    fn edit_csi(&mut self, seq: &Sequence<'_>, n: usize) {
        let mode = seq.params.get_or(0, 0);
        let fill = self.blank();
        match seq.action {
            b'J' => self.erase_display(mode),
            b'K' => self.erase_line(mode),
            b'L' => self.shift_lines(n, true),
            b'M' => self.shift_lines(n, false),
            b'P' => self.delete_chars(n),
            b'S' => self.screen.scroll_up(n, &fill),
            b'T' => self.screen.scroll_down(n, &fill),
            b'X' => self.erase_cells(self.cursor.col, self.cursor.col + n),
            b'@' => self.insert_blank(n),
            b'b' => self.repeat(n),
            _ => {}
        }
    }

    fn repeat(&mut self, count: usize) {
        let Some(ch) = self.last_char else { return };
        // больше экрана повторять незачем — защита от CSI 65535 b в цикле
        let limit = self.screen.rows.len() * self.screen.cols();
        (0..count.min(limit)).for_each(|_| self.put(ch));
    }

    fn control_csi(&mut self, seq: &Sequence<'_>, n: usize) {
        match seq.action {
            b'I' => self.tab(n, true),
            b'Z' => self.tab(n, false),
            b'g' => self.clear_tabs(seq.params.get_or(0, 0)),
            b'h' | b'l' if seq.params.get_or(0, 0) == 4 => self.modes.insert = seq.action == b'h',
            b'r' => {
                let bottom = param_or(seq, 1, self.screen.rows.len());
                self.set_scroll_region(n - 1, bottom.max(1) - 1);
            }
            b's' if self.modes.margins => {
                let right = param_or(seq, 1, self.screen.cols());
                self.set_margins(n - 1, right.max(1) - 1);
            }
            b's' => self.save_cursor(),
            b'u' => self.restore_cursor(),
            b'c' => self.reply.extend_from_slice(b"\x1b[?62;4;22c"),
            b'n' => self.status_report(seq.params.get_or(0, 0)),
            b't' => self.window_op(seq.params.get_or(0, 0)),
            _ => log::debug!(
                "{}",
                t!("неизвестный CSI: {seq}", seq = format!("{:?}", seq))
            ),
        }
    }

    // XTWINOPS: стек заголовка и запросы размеров
    fn window_op(&mut self, kind: u16) {
        match kind {
            22 if self.titles.len() < 10 => self.titles.push(self.title.clone()),
            23 => {
                if let Some(title) = self.titles.pop() {
                    self.title = title;
                }
            }
            _ => self.report_size(kind),
        }
    }

    fn clear_tabs(&mut self, mode: u16) {
        match mode {
            0 => self.tabs[self.cursor.col] = false,
            3 => self.tabs.fill(false),
            _ => {}
        }
    }

    fn status_report(&mut self, kind: u16) {
        match kind {
            5 => self.reply.extend_from_slice(b"\x1b[0n"),
            6 => {
                let base = if self.modes.origin {
                    self.screen.top
                } else {
                    0
                };
                let left = if self.modes.origin {
                    self.screen.left
                } else {
                    0
                };
                let row = self.cursor.row - base.min(self.cursor.row);
                let col = self.cursor.col.saturating_sub(left);
                let report = format!("\x1b[{};{}R", row + 1, col + 1);
                self.reply.extend_from_slice(report.as_bytes());
            }
            _ => {}
        }
    }

    fn private_csi(&mut self, seq: &Sequence<'_>) {
        if seq.action == b'S' {
            return self.graphics_limits(seq.params.get_or(0, 0));
        }
        if !matches!(seq.action, b'h' | b'l') {
            return log::debug!(
                "{}",
                t!(
                    "неизвестный приватный CSI: {seq}",
                    seq = format!("{:?}", seq)
                )
            );
        }
        let on = seq.action == b'h';
        for mode in seq.params.groups().filter_map(|g| g.first().copied()) {
            self.set_private_mode(mode, on);
        }
    }

    // XTSMGRAPHICS: программы спрашивают палитру и размер Sixel
    fn graphics_limits(&mut self, item: u16) {
        match item {
            1 => self.answer("\x1b[?1;0;256S".to_owned()),
            2 => self.answer("\x1b[?2;0;4096;4096S".to_owned()),
            _ => {}
        }
    }

    fn set_private_mode(&mut self, mode: u16, on: bool) {
        match mode {
            6 => {
                self.modes.origin = on;
                self.goto(0, 0);
            }
            69 => self.set_margin_mode(on),
            47 | 1047 => self.set_alternate(on),
            1048 if on => self.save_cursor(),
            1048 => self.restore_cursor(),
            1049 if on => {
                self.save_cursor();
                self.set_alternate(true);
            }
            1049 => {
                self.set_alternate(false);
                self.restore_cursor();
            }
            _ => self.modes.set_private(mode, on),
        }
    }
}

fn param_or(seq: &Sequence<'_>, index: usize, default: usize) -> usize {
    seq.params
        .groups()
        .nth(index)
        .and_then(|g| g.first().copied())
        .filter(|&v| v != 0)
        .map_or(default, usize::from)
}

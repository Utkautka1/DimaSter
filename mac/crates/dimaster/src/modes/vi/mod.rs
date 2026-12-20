//! Vi-режим: перемещение по выводу и копирование без мыши.

mod motion;
#[cfg(test)]
mod tests;

use dimaster_config::{Vim, VimKey, VimPress};
use dimaster_grid::{Match, Point, Selection, SelectionKind, Terminal};

use super::Press;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Vi {
    pub(crate) cursor: Point,
    // начало выделения и его вид
    anchor: Option<(Point, SelectionKind)>,
    // набранный перед движением счётчик
    count: usize,
    pending: Option<Pending>,
    // последний поиск символа для `;` и `,`
    found: Option<(char, bool, bool)>,
}

/// Команда, ждущая следующей клавиши.
#[derive(Debug, Clone, Copy)]
enum Pending {
    Find { back: bool, till: bool },
    Yank,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Stay,
    Exit,
    /// Скопировать выделение и выйти.
    Yank,
    Search,
    /// Перейти к следующему (`true`) или предыдущему совпадению.
    Match(bool),
}

fn chars(term: &Terminal, line: u64) -> Vec<char> {
    term.line(line)
        .map(|r| r.text())
        .unwrap_or_default()
        .chars()
        .collect()
}

impl Vi {
    pub(crate) fn new(cursor: Point) -> Self {
        Self {
            cursor,
            anchor: None,
            count: 0,
            pending: None,
            found: None,
        }
    }

    pub(crate) fn selection(&self) -> Option<Selection> {
        let (anchor, kind) = self.anchor?;
        Some(Selection {
            kind,
            anchor,
            head: self.cursor,
        })
    }

    /// Курсор встаёт на ближайшее совпадение по направлению, по кругу.
    pub(crate) fn jump(&mut self, matches: &[Match], forward: bool) {
        let at = self.cursor;
        let next = match forward {
            true => matches.iter().find(|m| m.start > at).or(matches.first()),
            false => matches
                .iter()
                .rev()
                .find(|m| m.start < at)
                .or(matches.last()),
        };
        if let Some(found) = next {
            self.cursor = found.start;
        }
    }

    fn line_by(&mut self, delta: i64, term: &Terminal) {
        let range = term.line_range();
        if range.is_empty() {
            return;
        }
        let line = self.cursor.line.saturating_add_signed(delta);
        self.cursor.line = line.clamp(range.start, range.end - 1);
    }

    // слово ищется в этой строке, а если его нет — в соседних
    fn word(&mut self, key: VimKey, term: &Terminal) {
        let big = matches!(key, VimKey::BigWord | VimKey::BigBack | VimKey::BigEnd);
        let find = match key {
            VimKey::Word | VimKey::BigWord => motion::next_word,
            VimKey::Back | VimKey::BigBack => motion::previous_word,
            _ => motion::word_end,
        };
        let step = if matches!(key, VimKey::Back | VimKey::BigBack) {
            -1
        } else {
            1
        };
        let mut from = Some(self.cursor.col);
        loop {
            if let Some(col) = find(&chars(term, self.cursor.line), from, big) {
                self.cursor.col = col;
                return;
            }
            let line = self.cursor.line;
            self.line_by(step, term);
            if self.cursor.line == line {
                return;
            }
            from = None;
        }
    }

    // пустые строки разделяют абзацы
    fn paragraph(&mut self, step: i64, term: &Terminal) {
        loop {
            let line = self.cursor.line;
            self.line_by(step, term);
            if self.cursor.line == line || chars(term, self.cursor.line).is_empty() {
                self.cursor.col = 0;
                return;
            }
        }
    }

    // `H`, `M`, `L`: строки видимой части вокруг курсора
    fn screen_line(&mut self, key: VimKey, scroll: usize, term: &Terminal) {
        let rows = term.screen().rows().len() as u64;
        let offset = match key {
            VimKey::ScreenTop => 0,
            VimKey::ScreenMiddle => rows / 2,
            _ => rows.saturating_sub(1),
        };
        self.cursor.line = term.visible_line(scroll) + offset;
        self.line_by(0, term);
    }

    fn column(&mut self, key: VimKey, term: &Terminal) {
        let text = chars(term, self.cursor.line);
        let last = term
            .screen()
            .rows()
            .first()
            .map_or(0, |r| r.cells.len().saturating_sub(1));
        self.cursor.col = match key {
            VimKey::Left => self.cursor.col.saturating_sub(1),
            VimKey::Right => (self.cursor.col + 1).min(last),
            VimKey::LineStart => 0,
            VimKey::FirstChar => text.iter().position(|c| !c.is_whitespace()).unwrap_or(0),
            _ => text.len().saturating_sub(1),
        };
    }

    fn lines(&mut self, key: VimKey, term: &Terminal) {
        let page = term.screen().rows().len() as i64;
        let delta = match key {
            VimKey::Down => 1,
            VimKey::Up => -1,
            VimKey::Top => i64::MIN,
            VimKey::Bottom => i64::MAX,
            VimKey::HalfUp => -page / 2,
            VimKey::HalfDown => page / 2,
            VimKey::PageUp => -page,
            _ => page,
        };
        self.line_by(delta, term);
    }

    fn motion(&mut self, key: VimKey, scroll: usize, term: &Terminal) {
        use VimKey as K;
        match key {
            K::Left | K::Right | K::LineStart | K::FirstChar | K::LineEnd => self.column(key, term),
            K::Word | K::Back | K::WordEnd | K::BigWord | K::BigBack | K::BigEnd => {
                self.word(key, term)
            }
            K::ParagraphBack => self.paragraph(-1, term),
            K::Paragraph => self.paragraph(1, term),
            K::ScreenTop | K::ScreenMiddle | K::ScreenBottom => self.screen_line(key, scroll, term),
            _ => self.lines(key, term),
        }
    }

    fn find(&mut self, wanted: char, back: bool, till: bool, term: &Terminal) {
        let text = chars(term, self.cursor.line);
        if let Some(col) = motion::find(&text, self.cursor.col, wanted, (back, till)) {
            self.cursor.col = col;
        }
    }

    fn repeat(&mut self, reverse: bool, term: &Terminal) {
        if let Some((wanted, back, till)) = self.found {
            self.find(wanted, back != reverse, till, term);
        }
    }

    // повторное нажатие той же клавиши снимает выделение
    fn toggle(&mut self, kind: SelectionKind) {
        self.anchor = match self.anchor {
            Some((_, current)) if current == kind => None,
            Some((anchor, _)) => Some((anchor, kind)),
            None => Some((self.cursor, kind)),
        };
    }

    // с выделением копирует сразу, иначе ждёт `y` или движение по слову
    fn yank(&mut self) -> Outcome {
        if self.anchor.is_some() {
            return Outcome::Yank;
        }
        self.pending = Some(Pending::Yank);
        Outcome::Stay
    }

    // `yy` берёт строки, `yw` и `ye` — до конца слова
    fn yank_over(&mut self, key: Option<VimKey>, term: &Terminal) -> Outcome {
        let kind = match key {
            Some(VimKey::Yank) => SelectionKind::Line,
            Some(VimKey::Word | VimKey::WordEnd) => SelectionKind::Simple,
            _ => return Outcome::Stay,
        };
        self.anchor = Some((self.cursor, kind));
        let extra = self.take_count().saturating_sub(1);
        match kind {
            SelectionKind::Line => self.line_by(extra as i64, term),
            _ => (0..=extra).for_each(|_| self.word(VimKey::WordEnd, term)),
        }
        Outcome::Yank
    }

    fn take_count(&mut self) -> usize {
        std::mem::take(&mut self.count).max(1)
    }

    fn command(&mut self, key: VimKey, scroll: usize, term: &Terminal) -> Outcome {
        use VimKey as K;
        match key {
            K::Quit | K::Insert => return Outcome::Exit,
            K::Yank => return self.yank(),
            K::Search => return Outcome::Search,
            K::NextMatch | K::PreviousMatch => return Outcome::Match(key == K::NextMatch),
            K::Select => self.toggle(SelectionKind::Simple),
            K::SelectLine => self.toggle(SelectionKind::Line),
            K::SelectBlock => self.toggle(SelectionKind::Block),
            K::Find | K::FindBack | K::Till | K::TillBack => {
                let back = matches!(key, K::FindBack | K::TillBack);
                let till = matches!(key, K::Till | K::TillBack);
                self.pending = Some(Pending::Find { back, till });
            }
            _ => self.repeated(key, scroll, term),
        }
        Outcome::Stay
    }

    fn repeated(&mut self, key: VimKey, scroll: usize, term: &Terminal) {
        // дальше конца истории повторять незачем
        let range = term.line_range();
        let times = self
            .take_count()
            .min((range.end - range.start) as usize + 1);
        for _ in 0..times {
            match key {
                VimKey::Repeat => self.repeat(false, term),
                VimKey::RepeatBack => self.repeat(true, term),
                _ => self.motion(key, scroll, term),
            }
        }
    }

    // цифры копят счётчик; одиночный ноль остаётся движением
    fn digit(&mut self, press: Press) -> bool {
        let Press::Char(ch) = press else { return false };
        let Some(digit) = ch.to_digit(10).filter(|&d| d > 0 || self.count > 0) else {
            return false;
        };
        self.count = self.count.saturating_mul(10).saturating_add(digit as usize);
        true
    }

    fn finish(&mut self, pending: Pending, press: Press, vim: &Vim, term: &Terminal) -> Outcome {
        match (pending, press) {
            (Pending::Find { back, till }, Press::Char(wanted)) => {
                self.found = Some((wanted, back, till));
                let most = dimaster_limits::VIM_FIND_REPEAT_MAX.size();
                (0..self.take_count().min(most)).for_each(|_| self.find(wanted, back, till, term));
                Outcome::Stay
            }
            (Pending::Yank, press) => self.yank_over(binding(press, vim), term),
            _ => Outcome::Stay,
        }
    }

    pub(crate) fn press(
        &mut self,
        press: Press,
        vim: &Vim,
        scroll: usize,
        term: &Terminal,
    ) -> Outcome {
        if press == Press::Escape {
            let idle = self.anchor.take().is_none() && self.pending.take().is_none();
            self.count = 0;
            return if idle { Outcome::Exit } else { Outcome::Stay };
        }
        if let Some(pending) = self.pending.take() {
            return self.finish(pending, press, vim, term);
        }
        if self.digit(press) {
            return Outcome::Stay;
        }
        match binding(press, vim) {
            Some(key) => self.command(key, scroll, term),
            None => Outcome::Stay,
        }
    }
}

// стрелки работают всегда, остальное — по настройкам
fn binding(press: Press, vim: &Vim) -> Option<VimKey> {
    let (ctrl, ch) = match press {
        Press::Left => return Some(VimKey::Left),
        Press::Right => return Some(VimKey::Right),
        Press::Up => return Some(VimKey::Up),
        Press::Down => return Some(VimKey::Down),
        Press::Char(ch) => (false, ch),
        Press::Ctrl(ch) => (true, ch),
        _ => return None,
    };
    vim.action(VimPress { ctrl, ch })
}

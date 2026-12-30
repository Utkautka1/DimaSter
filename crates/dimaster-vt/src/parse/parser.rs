//! Конечный автомат разбора. Состояние живёт между вызовами [`Parser::advance`].

use crate::strings::{StringBuf, StringKind};
use crate::utf8::{Decoded, Utf8};
use crate::{Params, Perform, Sequence};

const ESC: u8 = 0x1B;
const BEL: u8 = 0x07;
// CAN и SUB прерывают любую незаконченную последовательность
const CAN: u8 = 0x18;
const SUB: u8 = 0x1A;
const MAX_INTERMEDIATES: usize = 4;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum State {
    #[default]
    Ground,
    Escape,
    Csi,
    /// Некорректная CSI-последовательность: ждём финальный байт и отбрасываем.
    CsiIgnore,
    /// Параметры DCS до финального байта.
    DcsEntry,
    /// Некорректная DCS-последовательность: ждём финальный байт и глушим тело.
    DcsIgnore,
    /// Сбор тела OSC/DCS/APC.
    Str,
    /// ESC внутри строки: ждём `\` (терминатор ST).
    StrEscape,
}

/// Потоковый разборщик вывода программ.
#[derive(Debug, Default)]
pub struct Parser {
    state: State,
    params: Params,
    intermediates: Vec<u8>,
    // финальный байт DCS, запомненный до конца строки
    dcs_action: u8,
    string: StringBuf,
    utf8: Utf8,
}

impl Parser {
    /// Разбирает очередную порцию байтов; порции можно резать где угодно.
    ///
    /// Возвращает число разобранных байтов: меньше длины порции, только если
    /// получатель попросил паузу через [`Perform::paused`].
    pub fn advance<P: Perform>(&mut self, perform: &mut P, mut bytes: &[u8]) -> usize {
        let length = bytes.len();
        while let Some((&byte, rest)) = bytes.split_first() {
            if self.state == State::Ground && !self.utf8.is_pending() {
                let used = self.fast_ground(perform, bytes);
                if used > 0 {
                    bytes = &bytes[used..];
                } else if byte == ESC {
                    bytes = &bytes[self.fast_escape(perform, bytes)..];
                } else {
                    self.step(perform, byte);
                    bytes = rest;
                }
            } else {
                self.step(perform, byte);
                bytes = rest;
            }
            if perform.paused() {
                break;
            }
        }
        length - bytes.len()
    }

    // обычный текст идёт мимо автомата: сериями ASCII и целыми символами UTF-8
    #[inline]
    fn fast_ground<P: Perform>(&mut self, p: &mut P, bytes: &[u8]) -> usize {
        let run = printable_ascii_len(bytes);
        if run > 0 {
            p.print_ascii(&bytes[..run]);
            return run;
        }
        whole_char(bytes).map_or(0, |(ch, length)| {
            p.print(ch);
            length
        })
    }

    // быстрый проход ESC[...<final> для плотного SGR/truecolor-вывода без промежуточных байт
    #[inline]
    fn fast_escape<P: Perform>(&mut self, p: &mut P, bytes: &[u8]) -> usize {
        if bytes.len() < 2 || bytes[1] != b'[' {
            self.enter_escape();
            return 1;
        }
        self.params.clear();
        self.intermediates.clear();
        self.state = State::Csi;
        let mut i = 2;
        while i < bytes.len() {
            let b = bytes[i];
            if (b'0'..=b';').contains(&b) {
                self.params.feed(b);
                i += 1;
                continue;
            }
            if (0x40..=0x7E).contains(&b) {
                self.finish_sequence(p, b);
                return i + 1;
            }
            break;
        }
        i
    }

    fn step<P: Perform>(&mut self, p: &mut P, byte: u8) {
        match self.state {
            State::Str => self.in_string(p, byte),
            State::StrEscape => self.string_escape(p, byte),
            _ if self.utf8.is_pending() => self.decode(p, byte),
            _ => self.control_or_sequence(p, byte),
        }
    }

    fn control_or_sequence<P: Perform>(&mut self, p: &mut P, byte: u8) {
        match byte {
            ESC => self.enter_escape(),
            CAN | SUB => self.state = State::Ground,
            // C0 исполняются даже посреди CSI — так делает xterm
            0x00..=0x1F => p.execute(byte),
            0x7F => {}
            _ => match self.state {
                State::Ground => self.ground(p, byte),
                State::Escape => self.escape(p, byte),
                State::CsiIgnore | State::DcsIgnore => self.ignore_byte(byte),
                _ => self.sequence(p, byte),
            },
        }
    }

    fn ground<P: Perform>(&mut self, p: &mut P, byte: u8) {
        if byte < 0x80 {
            p.print(char::from(byte));
        } else {
            self.decode(p, byte);
        }
    }

    fn decode<P: Perform>(&mut self, p: &mut P, byte: u8) {
        match self.utf8.push(byte) {
            Decoded::Pending => {}
            Decoded::Char(ch) => p.print(ch),
            Decoded::Retry => {
                p.print(char::REPLACEMENT_CHARACTER);
                self.step(p, byte);
            }
        }
    }

    fn enter_escape(&mut self) {
        self.state = State::Escape;
        self.params.clear();
        self.intermediates.clear();
    }

    fn escape<P: Perform>(&mut self, p: &mut P, byte: u8) {
        match byte {
            b'[' => self.state = State::Csi,
            b']' => self.open_string(StringKind::Osc),
            b'P' => self.state = State::DcsEntry,
            b'_' => self.open_string(StringKind::Apc),
            b'X' | b'^' => self.open_string(StringKind::Ignored),
            0x20..=0x2F => self.collect(byte),
            0x30..=0x7E => {
                self.state = State::Ground;
                p.esc(self.sequence_view(byte));
            }
            _ => self.state = State::Ground,
        }
    }

    /// Общая часть CSI и DCS: параметры, префиксы, финальный байт.
    fn sequence<P: Perform>(&mut self, p: &mut P, byte: u8) {
        let has_inter = self.intermediates.iter().any(|b| (0x20..=0x2F).contains(b));
        match byte {
            b'0'..=b';' if !has_inter => self.params.feed(byte),
            0x3C..=0x3F if self.intermediates.is_empty() && !self.params.is_touched() => {
                self.collect(byte);
            }
            0x20..=0x2F => self.collect(byte),
            0x40..=0x7E => self.finish_sequence(p, byte),
            _ => self.enter_ignore(),
        }
    }

    fn ignore_byte(&mut self, byte: u8) {
        if (0x40..=0x7E).contains(&byte) {
            match self.state {
                State::DcsIgnore => self.open_string(StringKind::Ignored),
                _ => self.state = State::Ground,
            }
        }
    }

    fn enter_ignore(&mut self) {
        self.state = match self.state {
            State::DcsEntry | State::DcsIgnore => State::DcsIgnore,
            _ => State::CsiIgnore,
        };
    }

    fn finish_sequence<P: Perform>(&mut self, p: &mut P, byte: u8) {
        self.params.finish();
        if self.state == State::DcsEntry {
            self.dcs_action = byte;
            self.open_string(StringKind::Dcs);
        } else {
            self.state = State::Ground;
            p.csi(self.sequence_view(byte));
        }
    }

    fn sequence_view(&self, action: u8) -> Sequence<'_> {
        Sequence {
            params: &self.params,
            intermediates: &self.intermediates,
            action,
        }
    }

    fn collect(&mut self, byte: u8) {
        if self.intermediates.len() < MAX_INTERMEDIATES {
            self.intermediates.push(byte);
        } else if matches!(self.state, State::Csi | State::DcsEntry) {
            self.enter_ignore();
        }
    }

    fn open_string(&mut self, kind: StringKind) {
        self.string.open(kind);
        self.state = State::Str;
    }

    fn in_string<P: Perform>(&mut self, p: &mut P, byte: u8) {
        match byte {
            ESC => self.state = State::StrEscape,
            BEL if self.string.kind == StringKind::Osc => self.close_string(p),
            CAN | SUB => self.state = State::Ground,
            _ => self.string.push(byte),
        }
    }

    // Любой байт кроме `\` отменяет строку и начинает новую escape-команду
    fn string_escape<P: Perform>(&mut self, p: &mut P, byte: u8) {
        if byte == b'\\' {
            self.close_string(p);
        } else {
            self.enter_escape();
            self.step(p, byte);
        }
    }

    fn close_string<P: Perform>(&mut self, p: &mut P) {
        self.state = State::Ground;
        match self.string.kind {
            StringKind::Osc => p.osc(&self.string.data),
            StringKind::Dcs => p.dcs(self.sequence_view(self.dcs_action), &self.string.data),
            StringKind::Apc => p.apc(&self.string.data),
            StringKind::Ignored => {}
        }
    }
}

// символ, целиком лежащий в начале порции; разорванные разбирает автомат
// индекс первого байта вне 0x20..=0x7E в слове из 8 байт (SWAR без переносов)
#[inline]
fn first_non_ascii(chunk: &[u8]) -> Option<usize> {
    const HIGH: u64 = 0x8080_8080_8080_8080;
    const LOW_MASK: u64 = 0x7F7F_7F7F_7F7F_7F7F;
    let word = u64::from_le_bytes(chunk.try_into().ok()?);
    let masked = word & LOW_MASK;
    let low = !masked.wrapping_add(0x6060_6060_6060_6060);
    let del = masked.wrapping_add(0x0101_0101_0101_0101);
    let bad = (word | low | del) & HIGH;
    (bad != 0).then_some((bad.trailing_zeros() / 8) as usize)
}

// ищет длину префикса 0x20..=0x7E по 8 байт на чистом безопасном Rust (SWAR)
#[inline]
fn printable_ascii_len(bytes: &[u8]) -> usize {
    let mut offset = 0;
    while offset + 8 <= bytes.len() {
        if let Some(pos) = first_non_ascii(&bytes[offset..offset + 8]) {
            return offset + pos;
        }
        offset += 8;
    }
    let tail = bytes[offset..]
        .iter()
        .position(|b| !(0x20..=0x7E).contains(b));
    offset + tail.unwrap_or(bytes.len() - offset)
}

fn whole_char(bytes: &[u8]) -> Option<(char, usize)> {
    let length = match bytes.first()? {
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => return None,
    };
    let text = std::str::from_utf8(bytes.get(..length)?).ok()?;
    Some((text.chars().next()?, length))
}

#[cfg(test)]
mod tests {
    use super::printable_ascii_len;

    #[test]
    fn swar_matches_scalar_for_all_bytes_and_lanes() {
        for lane in 0..10 {
            for b in 0u8..=255 {
                let mut data = vec![b'A'; 12];
                data[lane] = b;
                let expected = data
                    .iter()
                    .position(|x| !(0x20..=0x7E).contains(x))
                    .unwrap_or(data.len());
                assert_eq!(printable_ascii_len(&data), expected, "lane={lane} byte={b}");
            }
        }
    }
}

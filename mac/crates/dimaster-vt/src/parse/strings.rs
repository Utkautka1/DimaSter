//! Буфер строковых последовательностей OSC, DCS и APC.

/// Тип открытой строковой последовательности.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StringKind {
    Osc,
    Dcs,
    Apc,
    /// SOS и PM: читаем до терминатора и выбрасываем.
    Ignored,
}

/// Накопленные данные строковой последовательности.
#[derive(Debug)]
pub(crate) struct StringBuf {
    pub(crate) kind: StringKind,
    pub(crate) data: Vec<u8>,
}

impl Default for StringBuf {
    fn default() -> Self {
        Self {
            kind: StringKind::Ignored,
            data: Vec::new(),
        }
    }
}

const RETAIN_STRING_BYTES: usize = 64 * 1024;

impl StringBuf {
    pub(crate) fn open(&mut self, kind: StringKind) {
        self.kind = kind;
        // После крупного OSC/APC не держим многомегабайтный буфер до конца сеанса.
        if self.data.capacity() > RETAIN_STRING_BYTES {
            self.data = Vec::new();
        } else {
            self.data.clear();
        }
    }

    pub(crate) fn push(&mut self, byte: u8) {
        if self.kind != StringKind::Ignored
            && self.data.len() < dimaster_limits::ESCAPE_STRING_BYTES.size()
        {
            self.data.push(byte);
        }
    }
}

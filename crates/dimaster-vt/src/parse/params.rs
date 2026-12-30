//! Числовые параметры CSI/DCS с поддержкой подпараметров через `:`.
//!
//! Хранит до `MAX_VALUES` значений прямо на стеке без аллокаций в куче:
//! это убирает косвенные обращения к памяти и проверки capacity в горячем
//! цикле разбора SGR/truecolor-последовательностей.

// Лимит защищает от бесконечного роста памяти на мусорном вводе.
const MAX_VALUES: usize = 32;

/// Список параметров; каждый параметр — группа из значения и подпараметров.
#[derive(Debug)]
pub struct Params {
    values: [u16; MAX_VALUES],
    len: usize,
    // starts[i] — индекс в values, с которого начинается i-я группа
    starts: [u8; MAX_VALUES],
    starts_len: usize,
    current: u16,
    sub: bool,
    touched: bool,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            values: [0; MAX_VALUES],
            len: 0,
            starts: [0; MAX_VALUES],
            starts_len: 0,
            current: 0,
            sub: false,
            touched: false,
        }
    }
}

impl Params {
    /// Группы по порядку: `38:2:1;4` даёт `[38,2,1]` и `[4]`.
    #[inline]
    pub fn groups(&self) -> impl Iterator<Item = &[u16]> {
        (0..self.starts_len).map(|i| {
            let start = usize::from(self.starts[i]);
            let end = if i + 1 < self.starts_len {
                usize::from(self.starts[i + 1])
            } else {
                self.len
            };
            &self.values[start..end]
        })
    }

    /// Значение i-го параметра; 0 и отсутствие заменяются на `default`.
    #[inline]
    pub fn get_or(&self, index: usize, default: u16) -> u16 {
        match self.groups().nth(index).and_then(|g| g.first()) {
            Some(&v) if v != 0 => v,
            _ => default,
        }
    }

    #[inline]
    pub(crate) fn is_touched(&self) -> bool {
        self.touched
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.len = 0;
        self.starts_len = 0;
        self.current = 0;
        self.sub = false;
        self.touched = false;
    }

    /// Принимает цифру, `;` или `:`.
    #[inline]
    pub(crate) fn feed(&mut self, byte: u8) {
        self.touched = true;
        match byte {
            b';' => self.commit(false),
            b':' => self.commit(true),
            _ => {
                let digit = u16::from(byte - b'0');
                self.current = self.current.saturating_mul(10).saturating_add(digit);
            }
        }
    }

    /// Закрывает последний параметр перед диспетчеризацией.
    #[inline]
    pub(crate) fn finish(&mut self) {
        if self.touched {
            self.commit(false);
        }
    }

    #[inline]
    fn commit(&mut self, next_is_sub: bool) {
        if self.len < MAX_VALUES {
            if !self.sub {
                self.starts[self.starts_len] = self.len as u8;
                self.starts_len += 1;
            }
            self.values[self.len] = self.current;
            self.len += 1;
        }
        self.current = 0;
        self.sub = next_is_sub;
    }
}

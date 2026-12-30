//! Ячейка сетки и её оформление.

/// Цвет: по умолчанию из темы, из палитры или прямой RGB.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    /// Цвет по умолчанию из текущей темы.
    #[default]
    Default,
    /// Индекс в 256-цветной палитре.
    Indexed(u8),
    /// Прямой цвет `(r, g, b)`.
    Rgb(u8, u8, u8),
}

/// Битовый набор атрибутов текста.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Flags(u16);

impl Flags {
    /// Жирное начертание (SGR 1).
    pub const BOLD: Self = Self(1);
    /// Тусклое начертание (SGR 2).
    pub const DIM: Self = Self(1 << 1);
    /// Курсивное начертание (SGR 3).
    pub const ITALIC: Self = Self(1 << 2);
    /// Мигающий текст (SGR 5).
    pub const BLINK: Self = Self(1 << 4);
    /// Инверсия цветов текста и фона (SGR 7).
    pub const INVERSE: Self = Self(1 << 5);
    /// Скрытый текст (SGR 8).
    pub const HIDDEN: Self = Self(1 << 6);
    /// Зачёркнутый текст (SGR 9).
    pub const STRIKE: Self = Self(1 << 7);
    /// Левая половина широкого символа.
    pub const WIDE: Self = Self(1 << 8);
    /// Правая, пустая половина широкого символа.
    pub const WIDE_TAIL: Self = Self(1 << 9);

    /// Проверяет, установлены ли все флаги из `other`.
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Включает или выключает указанные флаги.
    pub fn set(&mut self, other: Self, on: bool) {
        if on {
            self.0 |= other.0;
        } else {
            self.0 &= !other.0;
        }
    }
}

/// Вид подчёркивания (SGR 4:x).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Underline {
    /// Без подчёркивания.
    #[default]
    None,
    /// Одинарная сплошная линия.
    Single,
    /// Двойная линия.
    Double,
    /// Волнистая линия.
    Curly,
    /// Точечная линия.
    Dotted,
    /// Пунктирная линия.
    Dashed,
}

/// Оформление, применяемое к печатаемым символам.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// Цвет текста.
    pub fg: Color,
    /// Цвет фона.
    pub bg: Color,
    /// Битовые атрибуты текста.
    pub flags: Flags,
    /// Вид подчёркивания.
    pub underline: Underline,
    /// `Default` — цветом текста.
    pub underline_color: Color,
    // номер гиперссылки OSC 8, 0 — обычный текст
    pub(crate) link: u16,
}

/// Одна клетка экрана (компактный Copy-тип без Drop-проверок).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Базовый символ ячейки.
    pub ch: char,
    /// Оформление ячейки.
    pub style: Style,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            style: Style::default(),
        }
    }
}

impl Cell {
    /// Пустая клетка после стирания: сохраняет только фон (поведение BCE).
    pub fn blank(style: Style) -> Self {
        Self {
            style: Style {
                bg: style.bg,
                ..Style::default()
            },
            ..Self::default()
        }
    }

    /// Создаёт ячейку с заданным символом и стилем.
    pub fn new(ch: char, style: Style) -> Self {
        Self { ch, style }
    }
}

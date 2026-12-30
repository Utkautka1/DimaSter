#![allow(dead_code)]
//! Собственные типы окна, событий и клавиатуры (замена `winit` и `accesskit_winit`).

use std::ops::{BitOr, BitOrAssign};

/// Идентификатор окна.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct WindowId(pub(crate) u64);

/// Физический размер области вывода в пикселях.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PhysicalSize<T> {
    pub(crate) width: T,
    pub(crate) height: T,
}

impl<T> PhysicalSize<T> {
    pub(crate) const fn new(width: T, height: T) -> Self {
        Self { width, height }
    }
}

/// Физическая позиция курсора в пикселях.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct PhysicalPosition<T> {
    pub(crate) x: T,
    pub(crate) y: T,
}

impl<T> PhysicalPosition<T> {
    pub(crate) const fn new(x: T, y: T) -> Self {
        Self { x, y }
    }
}

/// Состояние кнопки или клавиши.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ElementState {
    Pressed,
    Released,
}

impl ElementState {
    pub(crate) const fn is_pressed(self) -> bool {
        matches!(self, Self::Pressed)
    }
}

/// Кнопка мыши.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    Other(u16),
}

/// Дельта прокрутки.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum MouseScrollDelta {
    LineDelta(f32, f32),
    PixelDelta(PhysicalPosition<f64>),
}

/// Направление изменения размера перетаскиванием границы.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResizeDirection {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

/// Вид указателя мыши.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CursorIcon {
    Default,
    Text,
    Pointer,
    NResize,
    SResize,
    EResize,
    WResize,
    NeResize,
    NwResize,
    SeResize,
    SwResize,
}

impl std::str::FromStr for CursorIcon {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "default" => Self::Default,
            "text" => Self::Text,
            "pointer" => Self::Pointer,
            "n-resize" => Self::NResize,
            "s-resize" => Self::SResize,
            "e-resize" => Self::EResize,
            "w-resize" => Self::WResize,
            "ne-resize" => Self::NeResize,
            "nw-resize" => Self::NwResize,
            "se-resize" => Self::SeResize,
            "sw-resize" => Self::SwResize,
            _ => return Err(()),
        })
    }
}

impl From<ResizeDirection> for CursorIcon {
    fn from(dir: ResizeDirection) -> Self {
        match dir {
            ResizeDirection::North => Self::NResize,
            ResizeDirection::South => Self::SResize,
            ResizeDirection::East => Self::EResize,
            ResizeDirection::West => Self::WResize,
            ResizeDirection::NorthEast => Self::NeResize,
            ResizeDirection::NorthWest => Self::NwResize,
            ResizeDirection::SouthEast => Self::SeResize,
            ResizeDirection::SouthWest => Self::SwResize,
        }
    }
}

/// Полноэкранный режим.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fullscreen {
    Borderless(Option<()>),
}

/// Запрос внимания пользователя.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UserAttentionType {
    Informational,
}

/// Событие IME (ввод композитных символов / иероглифов).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ime {
    Enabled,
    Preedit(String, Option<(usize, usize)>),
    Commit(String),
    Disabled,
}

/// Битовая маска активных модификаторов.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModifiersState(u8);

impl ModifiersState {
    pub(crate) const SHIFT: Self = Self(1 << 0);
    pub(crate) const CONTROL: Self = Self(1 << 1);
    pub(crate) const ALT: Self = Self(1 << 2);
    pub(crate) const SUPER: Self = Self(1 << 3);

    pub(crate) const fn empty() -> Self {
        Self(0)
    }

    pub(crate) const fn shift_key(self) -> bool {
        self.0 & Self::SHIFT.0 != 0
    }

    pub(crate) const fn control_key(self) -> bool {
        self.0 & Self::CONTROL.0 != 0
    }

    pub(crate) const fn alt_key(self) -> bool {
        self.0 & Self::ALT.0 != 0
    }

    pub(crate) const fn super_key(self) -> bool {
        self.0 & Self::SUPER.0 != 0
    }

    pub(crate) const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub(crate) const fn state(self) -> Self {
        self
    }
}

impl BitOr for ModifiersState {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for ModifiersState {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Именованные клавиши.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum NamedKey {
    Enter,
    Tab,
    Space,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    End,
    Home,
    PageDown,
    PageUp,
    Backspace,
    Clear,
    Delete,
    Insert,
    Escape,
    CapsLock,
    NumLock,
    ScrollLock,
    Pause,
    PrintScreen,
    ContextMenu,
    Shift,
    Control,
    Alt,
    AltGraph,
    Super,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
}

/// Нераспознанная логическая клавиша.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum NativeKey {
    Unidentified,
    Xkb(u32),
}

/// Нераспознанный физический код клавиши.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum NativeKeyCode {
    Unidentified,
    Xkb(u32),
}

/// Логическая клавиша (символ или именованная клавиша).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Named(NamedKey),
    Character(String),
    Unidentified(NativeKey),
}

/// Физический код клавиши на стандартной раскладке.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum KeyCode {
    Backquote,
    Backslash,
    BracketLeft,
    BracketRight,
    Comma,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Equal,
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Minus,
    Period,
    Quote,
    Semicolon,
    Slash,
    AltLeft,
    AltRight,
    Backspace,
    CapsLock,
    ContextMenu,
    ControlLeft,
    ControlRight,
    Enter,
    SuperLeft,
    SuperRight,
    ShiftLeft,
    ShiftRight,
    Space,
    Tab,
    Delete,
    End,
    Home,
    Insert,
    PageDown,
    PageUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    NumLock,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadAdd,
    NumpadComma,
    NumpadDecimal,
    NumpadDivide,
    NumpadEnter,
    NumpadEqual,
    NumpadMultiply,
    NumpadSubtract,
    Escape,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    PrintScreen,
    ScrollLock,
    Pause,
}

/// Физическая клавиша.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PhysicalKey {
    Code(KeyCode),
    Unidentified(NativeKeyCode),
}

/// Расположение клавиши (обычное или цифровая клавиатура / левая-правая).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum KeyLocation {
    Standard,
    Left,
    Right,
    Numpad,
}

/// Событие нажатия/отпускания клавиши.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyEvent {
    pub(crate) physical_key: PhysicalKey,
    pub(crate) logical_key: Key,
    pub(crate) key_without_modifiers: Key,
    pub(crate) text: Option<String>,
    pub(crate) text_all_modifiers: Option<String>,
    pub(crate) location: KeyLocation,
    pub(crate) state: ElementState,
    pub(crate) repeat: bool,
}

impl KeyEvent {
    /// Текст с учётом всех активных модификаторов (аналог `KeyEventExtModifierSupplement`).
    pub(crate) fn text_with_all_modifiers(&self) -> Option<&str> {
        self.text_all_modifiers.as_deref().or(self.text.as_deref())
    }

    pub(crate) fn key_without_modifiers(&self) -> Key {
        self.key_without_modifiers.clone()
    }
}

/// События окна.
#[derive(Debug, Clone)]
pub(crate) enum WindowEvent {
    CloseRequested,
    Resized(PhysicalSize<u32>),
    ScaleFactorChanged {
        scale_factor: f64,
    },
    Focused(bool),
    ModifiersChanged(ModifiersState),
    KeyboardInput {
        event: KeyEvent,
    },
    Ime(Ime),
    CursorMoved {
        position: PhysicalPosition<f64>,
    },
    CursorLeft,
    MouseInput {
        state: ElementState,
        button: MouseButton,
    },
    MouseWheel {
        delta: MouseScrollDelta,
    },
    RedrawRequested,
}

/// Управление ожиданием цикла событий.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ControlFlow {
    Wait,
    WaitUntil(std::time::Instant),
    Poll,
}

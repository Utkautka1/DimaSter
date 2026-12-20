#![forbid(unsafe_code)]
#![allow(dead_code)]
//! Чистая трансляция клавиатурных событий macOS (Carbon virtual keycodes и `NSEventModifierFlags`).
//!
//! Модуль не зависит от `objc2` и не содержит `unsafe`, чтобы таблицу кодов
//! и правила маппинга `Option`/`Command` можно было проверять unit-тестами в Linux CI.

use crate::platform::types::{
    ElementState, Key, KeyCode, KeyEvent, KeyLocation, ModifiersState, NamedKey, NativeKey,
    NativeKeyCode, PhysicalKey,
};

// Битовые флаги `NSEventModifierFlags` (AppKit).
/// Флаг Shift (`NSEventModifierFlagShift`).
pub(crate) const NS_MOD_SHIFT: u64 = 1 << 17;
/// Флаг Control (`NSEventModifierFlagControl`).
pub(crate) const NS_MOD_CONTROL: u64 = 1 << 18;
/// Флаг Option/Alt (`NSEventModifierFlagOption`).
pub(crate) const NS_MOD_OPTION: u64 = 1 << 19;
/// Флаг Command/Super (`NSEventModifierFlagCommand`).
pub(crate) const NS_MOD_COMMAND: u64 = 1 << 20;

/// Режим интерпретации клавиши Option как Alt (Meta/ESC-префикс в терминале).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OptionAsAlt {
    /// Оставить Option для ввода спецсимволов macOS.
    #[default]
    None,
    /// Превращать только левый Option в Alt.
    Left,
    /// Превращать только правый Option в Alt.
    Right,
    /// Превращать оба Option в Alt.
    Both,
}

/// Конфигурация маппинга клавиатурных модификаторов macOS.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MacosKeyConfig {
    /// Как интерпретировать клавишу Option.
    pub(crate) option_as_alt: OptionAsAlt,
    /// Отображать ли Command (`Cmd`) в `CONTROL` вместо `SUPER`.
    pub(crate) cmd_as_ctrl: bool,
}

/// Сырые поля клавиатурного события `NSEvent`.
#[derive(Debug, Clone)]
pub(crate) struct RawMacosKeyEvent {
    /// Виртуальный код клавиши Carbon (`[event keyCode]`).
    pub(crate) key_code: u16,
    /// Битовая маска `NSEventModifierFlags`.
    pub(crate) modifier_flags: u64,
    /// Символы с учётом модификаторов (`[event characters]`).
    pub(crate) characters: Option<String>,
    /// Символы без модификаторов (`[event charactersIgnoringModifiers]`).
    pub(crate) characters_ignoring_modifiers: Option<String>,
    /// Нажатие или отпускание клавиши.
    pub(crate) state: ElementState,
    /// Автоповтор при удержании клавиши.
    pub(crate) repeat: bool,
}

/// Переводит маску `NSEventModifierFlags` в `ModifiersState` с учётом конфига.
///
/// Правый/левый Option различаются по коду клавиши в событиях `flagsChanged`;
/// для обычных клавиш используется общий флаг `NS_MOD_OPTION`.
pub(crate) fn translate_modifiers(
    flags: u64,
    config: MacosKeyConfig,
    is_right_option: bool,
) -> ModifiersState {
    let mut state = ModifiersState::empty();
    if flags & NS_MOD_SHIFT != 0 {
        state |= ModifiersState::SHIFT;
    }
    if flags & NS_MOD_CONTROL != 0 {
        state |= ModifiersState::CONTROL;
    }
    if should_treat_option_as_alt(flags, config.option_as_alt, is_right_option) {
        state |= ModifiersState::ALT;
    }
    apply_command_modifier(&mut state, flags, config.cmd_as_ctrl);
    state
}

fn should_treat_option_as_alt(flags: u64, mode: OptionAsAlt, is_right_option: bool) -> bool {
    if flags & NS_MOD_OPTION == 0 {
        return false;
    }
    match mode {
        OptionAsAlt::None => false,
        OptionAsAlt::Left => !is_right_option,
        OptionAsAlt::Right => is_right_option,
        OptionAsAlt::Both => true,
    }
}

fn apply_command_modifier(state: &mut ModifiersState, flags: u64, cmd_as_ctrl: bool) {
    if flags & NS_MOD_COMMAND == 0 {
        return;
    }
    if cmd_as_ctrl {
        *state |= ModifiersState::CONTROL;
    } else {
        *state |= ModifiersState::SUPER;
    }
}

/// Определяет расположение клавиши (левая, правая, numpad, обычная).
pub(crate) fn key_location(key_code: u16) -> KeyLocation {
    match key_code {
        0x3B | 0x38 | 0x3A | 0x37 => KeyLocation::Left,
        0x3E | 0x3C | 0x3D | 0x36 => KeyLocation::Right,
        0x41 | 0x43 | 0x45 | 0x47 | 0x4B | 0x4C | 0x4E | 0x51..=0x59 | 0x5B | 0x5C => {
            KeyLocation::Numpad
        }
        _ => KeyLocation::Standard,
    }
}

/// Преобразует сырое событие клавиатуры macOS в `KeyEvent`.
pub(crate) fn translate_key_event(raw: &RawMacosKeyEvent) -> KeyEvent {
    let code = virtual_key_to_keycode(raw.key_code);
    let physical_key = code.map_or(
        PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
        PhysicalKey::Code,
    );
    let logical_key = resolve_logical_key(code, raw.characters.as_deref());
    let key_without_modifiers =
        resolve_logical_key(code, raw.characters_ignoring_modifiers.as_deref());
    KeyEvent {
        physical_key,
        logical_key,
        key_without_modifiers,
        text: filter_printable(raw.characters.as_deref()),
        text_all_modifiers: filter_printable(raw.characters.as_deref()),
        location: key_location(raw.key_code),
        state: raw.state,
        repeat: raw.repeat,
    }
}

fn resolve_logical_key(code: Option<KeyCode>, chars: Option<&str>) -> Key {
    if let Some(named) = code.and_then(keycode_to_named) {
        return Key::Named(named);
    }
    if let Some(text) = filter_printable(chars) {
        return Key::Character(text);
    }
    Key::Unidentified(NativeKey::Unidentified)
}

fn filter_printable(chars: Option<&str>) -> Option<String> {
    let text = chars?;
    if text.is_empty() {
        return None;
    }
    // AppKit кодирует стрелки и функциональные клавиши в области Private Use (U+F700..=U+F8FF).
    let is_control_or_pua = text
        .chars()
        .all(|c| c.is_control() || ('\u{F700}'..='\u{F8FF}').contains(&c));
    if is_control_or_pua {
        return None;
    }
    Some(text.to_owned())
}

/// Переводит виртуальный код клавиши Carbon в физический `KeyCode`.
pub(crate) fn virtual_key_to_keycode(key_code: u16) -> Option<KeyCode> {
    alpha_keycode(key_code)
        .or_else(|| digit_punct_keycode(key_code))
        .or_else(|| nav_mod_keycode(key_code))
        .or_else(|| fn_numpad_keycode(key_code))
}

fn alpha_keycode(key_code: u16) -> Option<KeyCode> {
    alpha_a_m(key_code).or_else(|| alpha_n_z(key_code))
}

fn alpha_a_m(key_code: u16) -> Option<KeyCode> {
    Some(match key_code {
        0x00 => KeyCode::KeyA,
        0x0B => KeyCode::KeyB,
        0x08 => KeyCode::KeyC,
        0x02 => KeyCode::KeyD,
        0x0E => KeyCode::KeyE,
        0x03 => KeyCode::KeyF,
        0x05 => KeyCode::KeyG,
        0x04 => KeyCode::KeyH,
        0x22 => KeyCode::KeyI,
        0x26 => KeyCode::KeyJ,
        0x28 => KeyCode::KeyK,
        0x25 => KeyCode::KeyL,
        0x2E => KeyCode::KeyM,
        _ => return None,
    })
}

fn alpha_n_z(key_code: u16) -> Option<KeyCode> {
    Some(match key_code {
        0x2D => KeyCode::KeyN,
        0x1F => KeyCode::KeyO,
        0x23 => KeyCode::KeyP,
        0x0C => KeyCode::KeyQ,
        0x0F => KeyCode::KeyR,
        0x01 => KeyCode::KeyS,
        0x11 => KeyCode::KeyT,
        0x20 => KeyCode::KeyU,
        0x09 => KeyCode::KeyV,
        0x0D => KeyCode::KeyW,
        0x07 => KeyCode::KeyX,
        0x10 => KeyCode::KeyY,
        0x06 => KeyCode::KeyZ,
        _ => return None,
    })
}

fn digit_punct_keycode(key_code: u16) -> Option<KeyCode> {
    Some(match key_code {
        0x1D => KeyCode::Digit0,
        0x12 => KeyCode::Digit1,
        0x13 => KeyCode::Digit2,
        0x14 => KeyCode::Digit3,
        0x15 => KeyCode::Digit4,
        0x17 => KeyCode::Digit5,
        0x16 => KeyCode::Digit6,
        0x1A => KeyCode::Digit7,
        0x1C => KeyCode::Digit8,
        0x19 => KeyCode::Digit9,
        0x18 => KeyCode::Equal,
        0x1B => KeyCode::Minus,
        0x1E => KeyCode::BracketRight,
        0x21 => KeyCode::BracketLeft,
        0x27 => KeyCode::Quote,
        0x29 => KeyCode::Semicolon,
        0x2A => KeyCode::Backslash,
        0x2B => KeyCode::Comma,
        0x2C => KeyCode::Slash,
        0x2F => KeyCode::Period,
        0x32 => KeyCode::Backquote,
        _ => return None,
    })
}

fn nav_mod_keycode(key_code: u16) -> Option<KeyCode> {
    mod_keycode(key_code).or_else(|| nav_keycode(key_code))
}

fn mod_keycode(key_code: u16) -> Option<KeyCode> {
    Some(match key_code {
        0x24 => KeyCode::Enter,
        0x30 => KeyCode::Tab,
        0x31 => KeyCode::Space,
        0x33 => KeyCode::Backspace,
        0x35 => KeyCode::Escape,
        0x36 => KeyCode::SuperRight,
        0x37 => KeyCode::SuperLeft,
        0x38 => KeyCode::ShiftLeft,
        0x39 => KeyCode::CapsLock,
        0x3A => KeyCode::AltLeft,
        0x3B => KeyCode::ControlLeft,
        0x3C => KeyCode::ShiftRight,
        0x3D => KeyCode::AltRight,
        0x3E => KeyCode::ControlRight,
        _ => return None,
    })
}

fn nav_keycode(key_code: u16) -> Option<KeyCode> {
    Some(match key_code {
        0x72 => KeyCode::Insert,
        0x73 => KeyCode::Home,
        0x74 => KeyCode::PageUp,
        0x75 => KeyCode::Delete,
        0x77 => KeyCode::End,
        0x79 => KeyCode::PageDown,
        0x7B => KeyCode::ArrowLeft,
        0x7C => KeyCode::ArrowRight,
        0x7D => KeyCode::ArrowDown,
        0x7E => KeyCode::ArrowUp,
        _ => return None,
    })
}

fn fn_numpad_keycode(key_code: u16) -> Option<KeyCode> {
    function_keycode(key_code).or_else(|| numpad_keycode(key_code))
}

fn function_keycode(key_code: u16) -> Option<KeyCode> {
    Some(match key_code {
        0x7A => KeyCode::F1,
        0x78 => KeyCode::F2,
        0x63 => KeyCode::F3,
        0x76 => KeyCode::F4,
        0x60 => KeyCode::F5,
        0x61 => KeyCode::F6,
        0x62 => KeyCode::F7,
        0x64 => KeyCode::F8,
        0x65 => KeyCode::F9,
        0x6D => KeyCode::F10,
        0x67 => KeyCode::F11,
        0x6F => KeyCode::F12,
        _ => return None,
    })
}

fn numpad_keycode(key_code: u16) -> Option<KeyCode> {
    Some(match key_code {
        0x4C => KeyCode::NumpadEnter,
        0x41 => KeyCode::NumpadDecimal,
        0x43 => KeyCode::NumpadMultiply,
        0x45 => KeyCode::NumpadAdd,
        0x4B => KeyCode::NumpadDivide,
        0x4E => KeyCode::NumpadSubtract,
        0x51 => KeyCode::NumpadEqual,
        0x52 => KeyCode::Numpad0,
        0x53 => KeyCode::Numpad1,
        0x54 => KeyCode::Numpad2,
        0x55 => KeyCode::Numpad3,
        0x56 => KeyCode::Numpad4,
        0x57 => KeyCode::Numpad5,
        0x58 => KeyCode::Numpad6,
        0x59 => KeyCode::Numpad7,
        0x5B => KeyCode::Numpad8,
        0x5C => KeyCode::Numpad9,
        _ => return None,
    })
}

/// Сопоставляет служебный `KeyCode` с именованной клавишей `NamedKey`.
pub(crate) fn keycode_to_named(code: KeyCode) -> Option<NamedKey> {
    named_control(code).or_else(|| named_function(code))
}

fn named_control(code: KeyCode) -> Option<NamedKey> {
    Some(match code {
        KeyCode::Enter | KeyCode::NumpadEnter => NamedKey::Enter,
        KeyCode::Tab => NamedKey::Tab,
        KeyCode::Space => NamedKey::Space,
        KeyCode::Backspace => NamedKey::Backspace,
        KeyCode::Delete => NamedKey::Delete,
        KeyCode::Escape => NamedKey::Escape,
        KeyCode::Insert => NamedKey::Insert,
        KeyCode::Home => NamedKey::Home,
        KeyCode::End => NamedKey::End,
        KeyCode::PageUp => NamedKey::PageUp,
        KeyCode::PageDown => NamedKey::PageDown,
        KeyCode::ArrowUp => NamedKey::ArrowUp,
        KeyCode::ArrowDown => NamedKey::ArrowDown,
        KeyCode::ArrowLeft => NamedKey::ArrowLeft,
        KeyCode::ArrowRight => NamedKey::ArrowRight,
        KeyCode::CapsLock => NamedKey::CapsLock,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => NamedKey::Shift,
        KeyCode::ControlLeft | KeyCode::ControlRight => NamedKey::Control,
        KeyCode::AltLeft | KeyCode::AltRight => NamedKey::Alt,
        KeyCode::SuperLeft | KeyCode::SuperRight => NamedKey::Super,
        _ => return None,
    })
}

fn named_function(code: KeyCode) -> Option<NamedKey> {
    Some(match code {
        KeyCode::F1 => NamedKey::F1,
        KeyCode::F2 => NamedKey::F2,
        KeyCode::F3 => NamedKey::F3,
        KeyCode::F4 => NamedKey::F4,
        KeyCode::F5 => NamedKey::F5,
        KeyCode::F6 => NamedKey::F6,
        KeyCode::F7 => NamedKey::F7,
        KeyCode::F8 => NamedKey::F8,
        KeyCode::F9 => NamedKey::F9,
        KeyCode::F10 => NamedKey::F10,
        KeyCode::F11 => NamedKey::F11,
        KeyCode::F12 => NamedKey::F12,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_alpha_nav_and_function_keycodes() {
        assert_eq!(virtual_key_to_keycode(0x00), Some(KeyCode::KeyA));
        assert_eq!(virtual_key_to_keycode(0x08), Some(KeyCode::KeyC));
        assert_eq!(virtual_key_to_keycode(0x24), Some(KeyCode::Enter));
        assert_eq!(virtual_key_to_keycode(0x7B), Some(KeyCode::ArrowLeft));
        assert_eq!(virtual_key_to_keycode(0x6F), Some(KeyCode::F12));
        assert_eq!(virtual_key_to_keycode(0xFF), None);
    }

    #[test]
    fn option_as_alt_modes_respect_side() {
        let flags = NS_MOD_OPTION;
        let none = MacosKeyConfig {
            option_as_alt: OptionAsAlt::None,
            cmd_as_ctrl: false,
        };
        assert!(!translate_modifiers(flags, none, false).alt_key());
        let left = MacosKeyConfig {
            option_as_alt: OptionAsAlt::Left,
            cmd_as_ctrl: false,
        };
        assert!(translate_modifiers(flags, left, false).alt_key());
        assert!(!translate_modifiers(flags, left, true).alt_key());
        let right = MacosKeyConfig {
            option_as_alt: OptionAsAlt::Right,
            cmd_as_ctrl: false,
        };
        assert!(!translate_modifiers(flags, right, false).alt_key());
        assert!(translate_modifiers(flags, right, true).alt_key());
        let both = MacosKeyConfig {
            option_as_alt: OptionAsAlt::Both,
            cmd_as_ctrl: false,
        };
        assert!(translate_modifiers(flags, both, false).alt_key());
        assert!(translate_modifiers(flags, both, true).alt_key());
    }

    #[test]
    fn cmd_as_ctrl_remaps_command_flag() {
        let default_cfg = MacosKeyConfig::default();
        let mods = translate_modifiers(NS_MOD_COMMAND | NS_MOD_SHIFT, default_cfg, false);
        assert!(mods.super_key());
        assert!(!mods.control_key());
        assert!(mods.shift_key());

        let remap_cfg = MacosKeyConfig {
            option_as_alt: OptionAsAlt::Both,
            cmd_as_ctrl: true,
        };
        let remapped = translate_modifiers(NS_MOD_COMMAND, remap_cfg, false);
        assert!(remapped.control_key());
        assert!(!remapped.super_key());
    }

    #[test]
    fn translates_printable_and_arrow_events() {
        let a_event = translate_key_event(&RawMacosKeyEvent {
            key_code: 0x00,
            modifier_flags: 0,
            characters: Some("a".to_owned()),
            characters_ignoring_modifiers: Some("a".to_owned()),
            state: ElementState::Pressed,
            repeat: false,
        });
        assert_eq!(a_event.physical_key, PhysicalKey::Code(KeyCode::KeyA));
        assert_eq!(a_event.logical_key, Key::Character("a".to_owned()));
        assert_eq!(a_event.text.as_deref(), Some("a"));

        let up_event = translate_key_event(&RawMacosKeyEvent {
            key_code: 0x7E,
            modifier_flags: 0,
            characters: Some("\u{F700}".to_owned()),
            characters_ignoring_modifiers: Some("\u{F700}".to_owned()),
            state: ElementState::Pressed,
            repeat: true,
        });
        assert_eq!(up_event.logical_key, Key::Named(NamedKey::ArrowUp));
        assert_eq!(up_event.text, None);
        assert!(up_event.repeat);
    }

    #[test]
    fn classifies_key_locations() {
        assert_eq!(key_location(0x38), KeyLocation::Left);
        assert_eq!(key_location(0x3C), KeyLocation::Right);
        assert_eq!(key_location(0x52), KeyLocation::Numpad);
        assert_eq!(key_location(0x00), KeyLocation::Standard);
    }
}

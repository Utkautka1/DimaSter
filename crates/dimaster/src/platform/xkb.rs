//! Нативная обработка раскладок, клавиш и модификаторов через `libxkbcommon`.

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::ptr;

use super::types::{
    ElementState, Key, KeyCode, KeyEvent, KeyLocation, ModifiersState, NamedKey, NativeKey,
    NativeKeyCode, PhysicalKey,
};

const XKB_CONTEXT_NO_FLAGS: u32 = 0;
const XKB_KEYMAP_FORMAT_TEXT_V1: u32 = 1;
const XKB_KEYMAP_COMPILE_NO_FLAGS: u32 = 0;
const XKB_STATE_MODS_EFFECTIVE: u32 = 1 << 3;

#[link(name = "xkbcommon")]
unsafe extern "C" {
    fn xkb_context_new(flags: u32) -> *mut c_void;
    fn xkb_context_unref(context: *mut c_void);
    fn xkb_keymap_new_from_string(
        context: *mut c_void,
        string: *const c_char,
        format: u32,
        flags: u32,
    ) -> *mut c_void;
    fn xkb_keymap_new_from_names(
        context: *mut c_void,
        names: *const c_void,
        flags: u32,
    ) -> *mut c_void;
    fn xkb_keymap_unref(keymap: *mut c_void);
    fn xkb_keymap_mod_get_index(keymap: *mut c_void, name: *const c_char) -> u32;
    fn xkb_state_new(keymap: *mut c_void) -> *mut c_void;
    fn xkb_state_unref(state: *mut c_void);
    fn xkb_state_update_mask(
        state: *mut c_void,
        depressed_mods: u32,
        latched_mods: u32,
        locked_mods: u32,
        depressed_layout: u32,
        latched_layout: u32,
        locked_layout: u32,
    ) -> u32;
    fn xkb_state_key_get_one_sym(state: *mut c_void, key: u32) -> u32;
    fn xkb_state_key_get_utf8(
        state: *mut c_void,
        key: u32,
        buffer: *mut c_char,
        size: usize,
    ) -> c_int;
    fn xkb_keysym_to_utf8(keysym: u32, buffer: *mut c_char, size: usize) -> c_int;
    fn xkb_state_mod_index_is_active(state: *mut c_void, idx: u32, type_: u32) -> c_int;
    fn xkb_keymap_key_repeats(keymap: *mut c_void, key: u32) -> c_int;
}

/// Состояние `xkbcommon` для окна/устройства.
pub(crate) struct Xkb {
    ctx: *mut c_void,
    keymap: *mut c_void,
    state: *mut c_void,
    unmod_state: *mut c_void,
    mod_shift: u32,
    mod_ctrl: u32,
    mod_alt: u32,
    mod_logo: u32,
}

impl Xkb {
    /// Создаёт контекст с системной раскладкой по умолчанию.
    pub(crate) fn new_default() -> Option<Self> {
        // SAFETY: стандартные вызовы libxkbcommon без невалидных указателей.
        unsafe {
            let ctx = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
            if ctx.is_null() {
                return None;
            }
            let keymap = xkb_keymap_new_from_names(ctx, ptr::null(), XKB_KEYMAP_COMPILE_NO_FLAGS);
            if keymap.is_null() {
                xkb_context_unref(ctx);
                return None;
            }
            Self::from_keymap(ctx, keymap)
        }
    }

    /// Обновляет keymap из строки (используется Wayland `wl_keyboard.keymap`).
    pub(crate) fn set_keymap_from_str(&mut self, data: &CStr) -> bool {
        // SAFETY: `self.ctx` валиден, `data` — нуль-терминированная строка.
        unsafe {
            let keymap = xkb_keymap_new_from_string(
                self.ctx,
                data.as_ptr(),
                XKB_KEYMAP_FORMAT_TEXT_V1,
                XKB_KEYMAP_COMPILE_NO_FLAGS,
            );
            if keymap.is_null() {
                return false;
            }
            let state = xkb_state_new(keymap);
            let unmod_state = xkb_state_new(keymap);
            if state.is_null() || unmod_state.is_null() {
                if !state.is_null() {
                    xkb_state_unref(state);
                }
                if !unmod_state.is_null() {
                    xkb_state_unref(unmod_state);
                }
                xkb_keymap_unref(keymap);
                return false;
            }
            xkb_state_unref(self.state);
            xkb_state_unref(self.unmod_state);
            xkb_keymap_unref(self.keymap);
            self.keymap = keymap;
            self.state = state;
            self.unmod_state = unmod_state;
            self.refresh_mod_indices();
            true
        }
    }

    unsafe fn from_keymap(ctx: *mut c_void, keymap: *mut c_void) -> Option<Self> {
        unsafe {
            let state = xkb_state_new(keymap);
            let unmod_state = xkb_state_new(keymap);
            if state.is_null() || unmod_state.is_null() {
                if !state.is_null() {
                    xkb_state_unref(state);
                }
                if !unmod_state.is_null() {
                    xkb_state_unref(unmod_state);
                }
                xkb_keymap_unref(keymap);
                xkb_context_unref(ctx);
                return None;
            }
            let mut this = Self {
                ctx,
                keymap,
                state,
                unmod_state,
                mod_shift: u32::MAX,
                mod_ctrl: u32::MAX,
                mod_alt: u32::MAX,
                mod_logo: u32::MAX,
            };
            this.refresh_mod_indices();
            Some(this)
        }
    }

    unsafe fn refresh_mod_indices(&mut self) {
        unsafe {
            self.mod_shift = xkb_keymap_mod_get_index(self.keymap, c"Shift".as_ptr());
            self.mod_ctrl = xkb_keymap_mod_get_index(self.keymap, c"Control".as_ptr());
            self.mod_alt = xkb_keymap_mod_get_index(self.keymap, c"Mod1".as_ptr());
            self.mod_logo = xkb_keymap_mod_get_index(self.keymap, c"Mod4".as_ptr());
        }
    }

    /// Обновляет маску модификаторов и возвращает текущее `ModifiersState`.
    pub(crate) fn update_mods(
        &mut self,
        depressed: u32,
        latched: u32,
        locked: u32,
        depressed_layout: u32,
        latched_layout: u32,
        locked_layout: u32,
    ) -> ModifiersState {
        // SAFETY: `self.state` и `self.unmod_state` валидны.
        unsafe {
            xkb_state_update_mask(
                self.state,
                depressed,
                latched,
                locked,
                depressed_layout,
                latched_layout,
                locked_layout,
            );
            xkb_state_update_mask(
                self.unmod_state,
                0,
                0,
                0,
                depressed_layout,
                latched_layout,
                locked_layout,
            );
            self.modifiers()
        }
    }

    /// Текущие активные модификаторы.
    pub(crate) fn modifiers(&self) -> ModifiersState {
        let mut mods = ModifiersState::empty();
        // SAFETY: `self.state` валиден.
        unsafe {
            let active = |idx: u32| {
                idx != u32::MAX
                    && xkb_state_mod_index_is_active(self.state, idx, XKB_STATE_MODS_EFFECTIVE) == 1
            };
            if active(self.mod_shift) {
                mods |= ModifiersState::SHIFT;
            }
            if active(self.mod_ctrl) {
                mods |= ModifiersState::CONTROL;
            }
            if active(self.mod_alt) {
                mods |= ModifiersState::ALT;
            }
            if active(self.mod_logo) {
                mods |= ModifiersState::SUPER;
            }
        }
        mods
    }

    /// Разбирает XKB-клавишу (`xkb_keycode` = evdev + 8) в `KeyEvent`.
    pub(crate) fn key_event(
        &self,
        xkb_keycode: u32,
        state: ElementState,
        repeat: bool,
    ) -> KeyEvent {
        let (physical_key, location) = map_evdev_code(xkb_keycode.saturating_sub(8));
        // SAFETY: `self.state` и `self.unmod_state` валидны.
        unsafe {
            let sym = xkb_state_key_get_one_sym(self.state, xkb_keycode);
            let sym_unmod = xkb_state_key_get_one_sym(self.unmod_state, xkb_keycode);
            let logical_key = map_keysym(sym);
            let key_without_modifiers = map_keysym(sym_unmod);
            let text_all = key_utf8(self.state, xkb_keycode);
            let text = if text_all.is_some() {
                text_all.clone()
            } else {
                keysym_utf8(sym)
            };
            KeyEvent {
                physical_key,
                logical_key,
                key_without_modifiers,
                text,
                text_all_modifiers: text_all,
                location,
                state,
                repeat,
            }
        }
    }

    pub(crate) fn key_repeats(&self, xkb_keycode: u32) -> bool {
        // SAFETY: `self.keymap` валиден.
        unsafe { xkb_keymap_key_repeats(self.keymap, xkb_keycode) == 1 }
    }
}

impl Drop for Xkb {
    fn drop(&mut self) {
        // SAFETY: освобождаем ресурсы в порядке, обратном созданию.
        unsafe {
            xkb_state_unref(self.unmod_state);
            xkb_state_unref(self.state);
            xkb_keymap_unref(self.keymap);
            xkb_context_unref(self.ctx);
        }
    }
}

unsafe fn key_utf8(state: *mut c_void, keycode: u32) -> Option<String> {
    let mut buf = [0u8; 64];
    let len = unsafe {
        xkb_state_key_get_utf8(state, keycode, buf.as_mut_ptr().cast::<c_char>(), buf.len())
    };
    if len <= 0 {
        return None;
    }
    let slice = &buf[..(len as usize).min(buf.len())];
    String::from_utf8(slice.to_vec())
        .ok()
        .filter(|s| !s.is_empty())
}

unsafe fn keysym_utf8(sym: u32) -> Option<String> {
    let mut buf = [0u8; 32];
    let len = unsafe { xkb_keysym_to_utf8(sym, buf.as_mut_ptr().cast::<c_char>(), buf.len()) };
    if len <= 1 {
        return None;
    }
    let slice = &buf[..(len as usize - 1).min(buf.len())];
    String::from_utf8(slice.to_vec())
        .ok()
        .filter(|s| !s.is_empty())
}

pub(crate) fn map_keysym(sym: u32) -> Key {
    if let Some(named) = named_keysym(sym) {
        return Key::Named(named);
    }
    // SAFETY: `xkb_keysym_to_utf8` безопасен для любого u32 keysym.
    if let Some(s) = unsafe { keysym_utf8(sym) } {
        return Key::Character(s);
    }
    Key::Unidentified(NativeKey::Xkb(sym))
}

fn named_keysym(sym: u32) -> Option<NamedKey> {
    Some(match sym {
        0xff08 => NamedKey::Backspace,
        0xff09 | 0xfe20 => NamedKey::Tab,
        0xff0b => NamedKey::Clear,
        0xff0d | 0xff8d => NamedKey::Enter,
        0xff13 => NamedKey::Pause,
        0xff14 => NamedKey::ScrollLock,
        0xff1b => NamedKey::Escape,
        0xff50 | 0xff95 => NamedKey::Home,
        0xff51 | 0xff96 => NamedKey::ArrowLeft,
        0xff52 | 0xff97 => NamedKey::ArrowUp,
        0xff53 | 0xff98 => NamedKey::ArrowRight,
        0xff54 | 0xff99 => NamedKey::ArrowDown,
        0xff55 | 0xff9a => NamedKey::PageUp,
        0xff56 | 0xff9b => NamedKey::PageDown,
        0xff57 | 0xff9c => NamedKey::End,
        0xff61 => NamedKey::PrintScreen,
        0xff63 | 0xff9e => NamedKey::Insert,
        0xff67 => NamedKey::ContextMenu,
        0xff7f => NamedKey::NumLock,
        0xffbe => NamedKey::F1,
        0xffbf => NamedKey::F2,
        0xffc0 => NamedKey::F3,
        0xffc1 => NamedKey::F4,
        0xffc2 => NamedKey::F5,
        0xffc3 => NamedKey::F6,
        0xffc4 => NamedKey::F7,
        0xffc5 => NamedKey::F8,
        0xffc6 => NamedKey::F9,
        0xffc7 => NamedKey::F10,
        0xffc8 => NamedKey::F11,
        0xffc9 => NamedKey::F12,
        0xffe1 | 0xffe2 => NamedKey::Shift,
        0xffe3 | 0xffe4 => NamedKey::Control,
        0xffe5 => NamedKey::CapsLock,
        0xffe9 | 0xffea => NamedKey::Alt,
        0xfe03 => NamedKey::AltGraph,
        0xffeb | 0xffec => NamedKey::Super,
        0xffff | 0xff9f => NamedKey::Delete,
        0x0020 | 0xff80 => NamedKey::Space,
        _ => return None,
    })
}

/// Маппинг Linux evdev keycode в `PhysicalKey` и `KeyLocation`.
pub(crate) fn map_evdev_code(evdev: c_uint) -> (PhysicalKey, KeyLocation) {
    use KeyCode::*;
    let (code, loc) = match evdev {
        1 => (Escape, KeyLocation::Standard),
        2 => (Digit1, KeyLocation::Standard),
        3 => (Digit2, KeyLocation::Standard),
        4 => (Digit3, KeyLocation::Standard),
        5 => (Digit4, KeyLocation::Standard),
        6 => (Digit5, KeyLocation::Standard),
        7 => (Digit6, KeyLocation::Standard),
        8 => (Digit7, KeyLocation::Standard),
        9 => (Digit8, KeyLocation::Standard),
        10 => (Digit9, KeyLocation::Standard),
        11 => (Digit0, KeyLocation::Standard),
        12 => (Minus, KeyLocation::Standard),
        13 => (Equal, KeyLocation::Standard),
        14 => (Backspace, KeyLocation::Standard),
        15 => (Tab, KeyLocation::Standard),
        16 => (KeyQ, KeyLocation::Standard),
        17 => (KeyW, KeyLocation::Standard),
        18 => (KeyE, KeyLocation::Standard),
        19 => (KeyR, KeyLocation::Standard),
        20 => (KeyT, KeyLocation::Standard),
        21 => (KeyY, KeyLocation::Standard),
        22 => (KeyU, KeyLocation::Standard),
        23 => (KeyI, KeyLocation::Standard),
        24 => (KeyO, KeyLocation::Standard),
        25 => (KeyP, KeyLocation::Standard),
        26 => (BracketLeft, KeyLocation::Standard),
        27 => (BracketRight, KeyLocation::Standard),
        28 => (Enter, KeyLocation::Standard),
        29 => (ControlLeft, KeyLocation::Left),
        30 => (KeyA, KeyLocation::Standard),
        31 => (KeyS, KeyLocation::Standard),
        32 => (KeyD, KeyLocation::Standard),
        33 => (KeyF, KeyLocation::Standard),
        34 => (KeyG, KeyLocation::Standard),
        35 => (KeyH, KeyLocation::Standard),
        36 => (KeyJ, KeyLocation::Standard),
        37 => (KeyK, KeyLocation::Standard),
        38 => (KeyL, KeyLocation::Standard),
        39 => (Semicolon, KeyLocation::Standard),
        40 => (Quote, KeyLocation::Standard),
        41 => (Backquote, KeyLocation::Standard),
        42 => (ShiftLeft, KeyLocation::Left),
        43 => (Backslash, KeyLocation::Standard),
        44 => (KeyZ, KeyLocation::Standard),
        45 => (KeyX, KeyLocation::Standard),
        46 => (KeyC, KeyLocation::Standard),
        47 => (KeyV, KeyLocation::Standard),
        48 => (KeyB, KeyLocation::Standard),
        49 => (KeyN, KeyLocation::Standard),
        50 => (KeyM, KeyLocation::Standard),
        51 => (Comma, KeyLocation::Standard),
        52 => (Period, KeyLocation::Standard),
        53 => (Slash, KeyLocation::Standard),
        54 => (ShiftRight, KeyLocation::Right),
        55 => (NumpadMultiply, KeyLocation::Numpad),
        56 => (AltLeft, KeyLocation::Left),
        57 => (Space, KeyLocation::Standard),
        58 => (CapsLock, KeyLocation::Standard),
        59 => (F1, KeyLocation::Standard),
        60 => (F2, KeyLocation::Standard),
        61 => (F3, KeyLocation::Standard),
        62 => (F4, KeyLocation::Standard),
        63 => (F5, KeyLocation::Standard),
        64 => (F6, KeyLocation::Standard),
        65 => (F7, KeyLocation::Standard),
        66 => (F8, KeyLocation::Standard),
        67 => (F9, KeyLocation::Standard),
        68 => (F10, KeyLocation::Standard),
        69 => (NumLock, KeyLocation::Numpad),
        70 => (ScrollLock, KeyLocation::Standard),
        71 => (Numpad7, KeyLocation::Numpad),
        72 => (Numpad8, KeyLocation::Numpad),
        73 => (Numpad9, KeyLocation::Numpad),
        74 => (NumpadSubtract, KeyLocation::Numpad),
        75 => (Numpad4, KeyLocation::Numpad),
        76 => (Numpad5, KeyLocation::Numpad),
        77 => (Numpad6, KeyLocation::Numpad),
        78 => (NumpadAdd, KeyLocation::Numpad),
        79 => (Numpad1, KeyLocation::Numpad),
        80 => (Numpad2, KeyLocation::Numpad),
        81 => (Numpad3, KeyLocation::Numpad),
        82 => (Numpad0, KeyLocation::Numpad),
        83 => (NumpadDecimal, KeyLocation::Numpad),
        87 => (F11, KeyLocation::Standard),
        88 => (F12, KeyLocation::Standard),
        96 => (NumpadEnter, KeyLocation::Numpad),
        97 => (ControlRight, KeyLocation::Right),
        98 => (NumpadDivide, KeyLocation::Numpad),
        99 => (PrintScreen, KeyLocation::Standard),
        100 => (AltRight, KeyLocation::Right),
        102 => (Home, KeyLocation::Standard),
        103 => (ArrowUp, KeyLocation::Standard),
        104 => (PageUp, KeyLocation::Standard),
        105 => (ArrowLeft, KeyLocation::Standard),
        106 => (ArrowRight, KeyLocation::Standard),
        107 => (End, KeyLocation::Standard),
        108 => (ArrowDown, KeyLocation::Standard),
        109 => (PageDown, KeyLocation::Standard),
        110 => (Insert, KeyLocation::Standard),
        111 => (Delete, KeyLocation::Standard),
        117 => (NumpadEqual, KeyLocation::Numpad),
        119 => (Pause, KeyLocation::Standard),
        121 => (NumpadComma, KeyLocation::Numpad),
        125 => (SuperLeft, KeyLocation::Left),
        126 => (SuperRight, KeyLocation::Right),
        127 => (ContextMenu, KeyLocation::Standard),
        _ => {
            return (
                PhysicalKey::Unidentified(NativeKeyCode::Xkb(evdev + 8)),
                KeyLocation::Standard,
            );
        }
    };
    (PhysicalKey::Code(code), loc)
}

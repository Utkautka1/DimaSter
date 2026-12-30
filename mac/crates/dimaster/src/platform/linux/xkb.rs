//! Нативная обработка раскладок, клавиш и модификаторов через `libxkbcommon`.

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::ptr;

use crate::platform::types::{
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
            let Some((state, unmod_state)) = create_states(keymap) else {
                xkb_keymap_unref(keymap);
                return false;
            };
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
            let Some((state, unmod_state)) = create_states(keymap) else {
                xkb_keymap_unref(keymap);
                xkb_context_unref(ctx);
                return None;
            };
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

unsafe fn create_states(keymap: *mut c_void) -> Option<(*mut c_void, *mut c_void)> {
    let state = unsafe { xkb_state_new(keymap) };
    let unmod_state = unsafe { xkb_state_new(keymap) };
    if state.is_null() || unmod_state.is_null() {
        unsafe { release_states(state, unmod_state) };
        return None;
    }
    Some((state, unmod_state))
}

unsafe fn release_states(state: *mut c_void, unmod_state: *mut c_void) {
    if !state.is_null() {
        unsafe { xkb_state_unref(state) }
    }
    if !unmod_state.is_null() {
        unsafe { xkb_state_unref(unmod_state) }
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
    named_keysym_group_0(sym)
        .or_else(|| named_keysym_group_1(sym))
        .or_else(|| named_keysym_group_2(sym))
}

fn named_keysym_group_0(sym: u32) -> Option<NamedKey> {
    match sym {
        0xff08 => Some(NamedKey::Backspace),
        0xff09 | 0xfe20 => Some(NamedKey::Tab),
        0xff0b => Some(NamedKey::Clear),
        0xff0d | 0xff8d => Some(NamedKey::Enter),
        0xff13 => Some(NamedKey::Pause),
        0xff14 => Some(NamedKey::ScrollLock),
        0xff1b => Some(NamedKey::Escape),
        0xff50 | 0xff95 => Some(NamedKey::Home),
        0xff51 | 0xff96 => Some(NamedKey::ArrowLeft),
        0xff52 | 0xff97 => Some(NamedKey::ArrowUp),
        0xff53 | 0xff98 => Some(NamedKey::ArrowRight),
        0xff54 | 0xff99 => Some(NamedKey::ArrowDown),
        0xff55 | 0xff9a => Some(NamedKey::PageUp),
        0xff56 | 0xff9b => Some(NamedKey::PageDown),
        0xff57 | 0xff9c => Some(NamedKey::End),
        _ => None,
    }
}

fn named_keysym_group_1(sym: u32) -> Option<NamedKey> {
    match sym {
        0xff61 => Some(NamedKey::PrintScreen),
        0xff63 | 0xff9e => Some(NamedKey::Insert),
        0xff67 => Some(NamedKey::ContextMenu),
        0xff7f => Some(NamedKey::NumLock),
        0xffbe => Some(NamedKey::F1),
        0xffbf => Some(NamedKey::F2),
        0xffc0 => Some(NamedKey::F3),
        0xffc1 => Some(NamedKey::F4),
        0xffc2 => Some(NamedKey::F5),
        0xffc3 => Some(NamedKey::F6),
        0xffc4 => Some(NamedKey::F7),
        0xffc5 => Some(NamedKey::F8),
        0xffc6 => Some(NamedKey::F9),
        0xffc7 => Some(NamedKey::F10),
        0xffc8 => Some(NamedKey::F11),
        _ => None,
    }
}

fn named_keysym_group_2(sym: u32) -> Option<NamedKey> {
    match sym {
        0xffc9 => Some(NamedKey::F12),
        0xffe1 | 0xffe2 => Some(NamedKey::Shift),
        0xffe3 | 0xffe4 => Some(NamedKey::Control),
        0xffe5 => Some(NamedKey::CapsLock),
        0xffe9 | 0xffea => Some(NamedKey::Alt),
        0xfe03 => Some(NamedKey::AltGraph),
        0xffeb | 0xffec => Some(NamedKey::Super),
        0xffff | 0xff9f => Some(NamedKey::Delete),
        0x0020 | 0xff80 => Some(NamedKey::Space),
        _ => None,
    }
}
/// Маппинг Linux evdev keycode в `PhysicalKey` и `KeyLocation`.
pub(crate) fn map_evdev_code(evdev: c_uint) -> (PhysicalKey, KeyLocation) {
    let mapped = match evdev {
        ..=17 => evdev_group_0(evdev),
        18..=34 => evdev_group_1(evdev),
        35..=51 => evdev_group_2(evdev),
        52..=68 => evdev_group_3(evdev),
        69..=92 => evdev_group_4(evdev),
        93..=120 => evdev_group_5(evdev),
        121.. => evdev_group_6(evdev),
    };
    match mapped {
        Some((code, location)) => (PhysicalKey::Code(code), location),
        None => (
            PhysicalKey::Unidentified(NativeKeyCode::Xkb(evdev + 8)),
            KeyLocation::Standard,
        ),
    }
}

fn evdev_group_0(evdev: c_uint) -> Option<(KeyCode, KeyLocation)> {
    use KeyCode::*;
    match evdev {
        1 => Some((Escape, KeyLocation::Standard)),
        2 => Some((Digit1, KeyLocation::Standard)),
        3 => Some((Digit2, KeyLocation::Standard)),
        4 => Some((Digit3, KeyLocation::Standard)),
        5 => Some((Digit4, KeyLocation::Standard)),
        6 => Some((Digit5, KeyLocation::Standard)),
        7 => Some((Digit6, KeyLocation::Standard)),
        8 => Some((Digit7, KeyLocation::Standard)),
        9 => Some((Digit8, KeyLocation::Standard)),
        10 => Some((Digit9, KeyLocation::Standard)),
        11 => Some((Digit0, KeyLocation::Standard)),
        12 => Some((Minus, KeyLocation::Standard)),
        13 => Some((Equal, KeyLocation::Standard)),
        14 => Some((Backspace, KeyLocation::Standard)),
        15 => Some((Tab, KeyLocation::Standard)),
        16 => Some((KeyQ, KeyLocation::Standard)),
        17 => Some((KeyW, KeyLocation::Standard)),
        _ => None,
    }
}
fn evdev_group_1(evdev: c_uint) -> Option<(KeyCode, KeyLocation)> {
    use KeyCode::*;
    match evdev {
        18 => Some((KeyE, KeyLocation::Standard)),
        19 => Some((KeyR, KeyLocation::Standard)),
        20 => Some((KeyT, KeyLocation::Standard)),
        21 => Some((KeyY, KeyLocation::Standard)),
        22 => Some((KeyU, KeyLocation::Standard)),
        23 => Some((KeyI, KeyLocation::Standard)),
        24 => Some((KeyO, KeyLocation::Standard)),
        25 => Some((KeyP, KeyLocation::Standard)),
        26 => Some((BracketLeft, KeyLocation::Standard)),
        27 => Some((BracketRight, KeyLocation::Standard)),
        28 => Some((Enter, KeyLocation::Standard)),
        29 => Some((ControlLeft, KeyLocation::Left)),
        30 => Some((KeyA, KeyLocation::Standard)),
        31 => Some((KeyS, KeyLocation::Standard)),
        32 => Some((KeyD, KeyLocation::Standard)),
        33 => Some((KeyF, KeyLocation::Standard)),
        34 => Some((KeyG, KeyLocation::Standard)),
        _ => None,
    }
}
fn evdev_group_2(evdev: c_uint) -> Option<(KeyCode, KeyLocation)> {
    use KeyCode::*;
    match evdev {
        35 => Some((KeyH, KeyLocation::Standard)),
        36 => Some((KeyJ, KeyLocation::Standard)),
        37 => Some((KeyK, KeyLocation::Standard)),
        38 => Some((KeyL, KeyLocation::Standard)),
        39 => Some((Semicolon, KeyLocation::Standard)),
        40 => Some((Quote, KeyLocation::Standard)),
        41 => Some((Backquote, KeyLocation::Standard)),
        42 => Some((ShiftLeft, KeyLocation::Left)),
        43 => Some((Backslash, KeyLocation::Standard)),
        44 => Some((KeyZ, KeyLocation::Standard)),
        45 => Some((KeyX, KeyLocation::Standard)),
        46 => Some((KeyC, KeyLocation::Standard)),
        47 => Some((KeyV, KeyLocation::Standard)),
        48 => Some((KeyB, KeyLocation::Standard)),
        49 => Some((KeyN, KeyLocation::Standard)),
        50 => Some((KeyM, KeyLocation::Standard)),
        51 => Some((Comma, KeyLocation::Standard)),
        _ => None,
    }
}
fn evdev_group_3(evdev: c_uint) -> Option<(KeyCode, KeyLocation)> {
    use KeyCode::*;
    match evdev {
        52 => Some((Period, KeyLocation::Standard)),
        53 => Some((Slash, KeyLocation::Standard)),
        54 => Some((ShiftRight, KeyLocation::Right)),
        55 => Some((NumpadMultiply, KeyLocation::Numpad)),
        56 => Some((AltLeft, KeyLocation::Left)),
        57 => Some((Space, KeyLocation::Standard)),
        58 => Some((CapsLock, KeyLocation::Standard)),
        59 => Some((F1, KeyLocation::Standard)),
        60 => Some((F2, KeyLocation::Standard)),
        61 => Some((F3, KeyLocation::Standard)),
        62 => Some((F4, KeyLocation::Standard)),
        63 => Some((F5, KeyLocation::Standard)),
        64 => Some((F6, KeyLocation::Standard)),
        65 => Some((F7, KeyLocation::Standard)),
        66 => Some((F8, KeyLocation::Standard)),
        67 => Some((F9, KeyLocation::Standard)),
        68 => Some((F10, KeyLocation::Standard)),
        _ => None,
    }
}
fn evdev_group_4(evdev: c_uint) -> Option<(KeyCode, KeyLocation)> {
    use KeyCode::*;
    match evdev {
        69 => Some((NumLock, KeyLocation::Numpad)),
        70 => Some((ScrollLock, KeyLocation::Standard)),
        71 => Some((Numpad7, KeyLocation::Numpad)),
        72 => Some((Numpad8, KeyLocation::Numpad)),
        73 => Some((Numpad9, KeyLocation::Numpad)),
        74 => Some((NumpadSubtract, KeyLocation::Numpad)),
        75 => Some((Numpad4, KeyLocation::Numpad)),
        76 => Some((Numpad5, KeyLocation::Numpad)),
        77 => Some((Numpad6, KeyLocation::Numpad)),
        78 => Some((NumpadAdd, KeyLocation::Numpad)),
        79 => Some((Numpad1, KeyLocation::Numpad)),
        80 => Some((Numpad2, KeyLocation::Numpad)),
        81 => Some((Numpad3, KeyLocation::Numpad)),
        82 => Some((Numpad0, KeyLocation::Numpad)),
        83 => Some((NumpadDecimal, KeyLocation::Numpad)),
        87 => Some((F11, KeyLocation::Standard)),
        88 => Some((F12, KeyLocation::Standard)),
        _ => None,
    }
}
fn evdev_group_5(evdev: c_uint) -> Option<(KeyCode, KeyLocation)> {
    use KeyCode::*;
    match evdev {
        96 => Some((NumpadEnter, KeyLocation::Numpad)),
        97 => Some((ControlRight, KeyLocation::Right)),
        98 => Some((NumpadDivide, KeyLocation::Numpad)),
        99 => Some((PrintScreen, KeyLocation::Standard)),
        100 => Some((AltRight, KeyLocation::Right)),
        102 => Some((Home, KeyLocation::Standard)),
        103 => Some((ArrowUp, KeyLocation::Standard)),
        104 => Some((PageUp, KeyLocation::Standard)),
        105 => Some((ArrowLeft, KeyLocation::Standard)),
        106 => Some((ArrowRight, KeyLocation::Standard)),
        107 => Some((End, KeyLocation::Standard)),
        108 => Some((ArrowDown, KeyLocation::Standard)),
        109 => Some((PageDown, KeyLocation::Standard)),
        110 => Some((Insert, KeyLocation::Standard)),
        111 => Some((Delete, KeyLocation::Standard)),
        117 => Some((NumpadEqual, KeyLocation::Numpad)),
        119 => Some((Pause, KeyLocation::Standard)),
        _ => None,
    }
}
fn evdev_group_6(evdev: c_uint) -> Option<(KeyCode, KeyLocation)> {
    use KeyCode::*;
    match evdev {
        121 => Some((NumpadComma, KeyLocation::Numpad)),
        125 => Some((SuperLeft, KeyLocation::Left)),
        126 => Some((SuperRight, KeyLocation::Right)),
        127 => Some((ContextMenu, KeyLocation::Standard)),
        _ => None,
    }
}

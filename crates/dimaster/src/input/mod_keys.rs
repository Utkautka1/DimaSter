//! Отслеживание чистых нажатий, пар и двойных тапов модификаторов (`Shift+Shift` и др.).

use std::time::{Duration, Instant};

use dimaster_config::{Binding, Chord, Mods};
use winit::event::KeyEvent;
use winit::keyboard::{Key, NamedKey, PhysicalKey};

use crate::app::view::View;
use crate::input::binds;
use crate::input::keymap::Found;
use crate::input::physical_name;
use crate::modes::Mode;

/// Логический тип клавиши-модификатора.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModKind {
    Shift,
    Ctrl,
    Alt,
    Super,
}

impl ModKind {
    pub(crate) fn from_key(key: &Key) -> Option<Self> {
        match key {
            Key::Named(NamedKey::Shift) => Some(Self::Shift),
            Key::Named(NamedKey::Control) => Some(Self::Ctrl),
            Key::Named(NamedKey::Alt) => Some(Self::Alt),
            Key::Named(NamedKey::Super) => Some(Self::Super),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Shift => "shift",
            Self::Ctrl => "ctrl",
            Self::Alt => "alt",
            Self::Super => "super",
        }
    }

    pub(crate) fn with_flag(self, mut mods: Mods) -> Mods {
        match self {
            Self::Shift => mods.shift = true,
            Self::Ctrl => mods.ctrl = true,
            Self::Alt => mods.alt = true,
            Self::Super => mods.logo = true,
        }
        mods
    }
}

/// Отложенное одиночное нажатие модификатора (ждёт возможного второго тапа).
#[derive(Debug, Clone)]
pub(crate) struct PendingSingle {
    pub(crate) kind: ModKind,
    pub(crate) physical: String,
    pub(crate) others: Mods,
    pub(crate) deadline: Instant,
}

/// Итог обработки события клавиши-модификатора.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ModAction {
    None,
    /// Нажата пара одного типа: либо второй физический (L+R), либо двойной тап.
    PairPress {
        kind: ModKind,
        physical: String,
        others: Mods,
    },
    /// Отпущен чистый одиночный модификатор (без других клавиш между нажатием и отпусканием).
    ReleasedTap {
        kind: ModKind,
        physical: String,
        others: Mods,
        deadline: Instant,
    },
}

/// Ожидающее второго тапа обычное нажатие в режиме перепривязки.
#[derive(Debug, Clone)]
pub(crate) struct PendingKeyRebind {
    pub(crate) pair: binds::Pair,
    pub(crate) deadline: Instant,
}

/// Состояние нажатых и недавних модификаторов окна.
#[derive(Debug, Default)]
pub(crate) struct ModTracker {
    held: Vec<(PhysicalKey, ModKind)>,
    clean_press: Option<(PhysicalKey, ModKind)>,
    last_tap: Option<(ModKind, Mods, Instant)>,
    pub(crate) pending: Option<PendingSingle>,
    pub(crate) pending_rebind: Option<PendingKeyRebind>,
}

impl ModTracker {
    pub(crate) fn clear(&mut self) {
        self.held.clear();
        self.clean_press = None;
        self.last_tap = None;
        self.pending = None;
        self.pending_rebind = None;
    }

    /// Сбрасывает одиночный тап при нажатии любой обычной клавиши.
    pub(crate) fn on_non_modifier(&mut self) {
        self.clean_press = None;
        self.last_tap = None;
        self.pending = None;
    }

    pub(crate) fn held_except(&self, skip: ModKind) -> Mods {
        let mut mods = Mods::default();
        for &(_, k) in &self.held {
            if k != skip {
                mods = k.with_flag(mods);
            }
        }
        mods
    }

    pub(crate) fn on_event(
        &mut self,
        physical: PhysicalKey,
        kind: ModKind,
        pressed: bool,
        repeat: bool,
        now: Instant,
        window: Duration,
    ) -> ModAction {
        match pressed {
            true => self.on_press(physical, kind, repeat, now, window),
            false => self.on_release(physical, kind, now, window),
        }
    }

    fn record_hold(&mut self, physical: PhysicalKey, kind: ModKind) -> (bool, bool, Mods) {
        let same = self.held.iter().any(|&(p, k)| k == kind && p != physical);
        let other = self.held.iter().any(|&(_, k)| k != kind);
        let others = self.held_except(kind);
        if !self.held.iter().any(|&(p, _)| p == physical) {
            self.held.push((physical, kind));
        }
        (same, other, others)
    }

    fn on_press(
        &mut self,
        physical: PhysicalKey,
        kind: ModKind,
        repeat: bool,
        now: Instant,
        window: Duration,
    ) -> ModAction {
        if repeat {
            self.clean_press = None;
            return ModAction::None;
        }
        let (same_held, other_held, others) = self.record_hold(physical, kind);
        let tap = self
            .last_tap
            .take()
            .is_some_and(|(k, m, t)| k == kind && m == others && now.duration_since(t) < window);
        self.pending = None;
        if same_held || tap {
            self.clean_press = None;
            return ModAction::PairPress {
                kind,
                physical: physical_name(physical),
                others,
            };
        }
        self.clean_press = (!other_held).then_some((physical, kind));
        ModAction::None
    }

    fn on_release(
        &mut self,
        physical: PhysicalKey,
        kind: ModKind,
        now: Instant,
        window: Duration,
    ) -> ModAction {
        self.held.retain(|&(p, _)| p != physical);
        if self.clean_press.take() != Some((physical, kind)) {
            return ModAction::None;
        }
        let others = self.held_except(kind);
        self.last_tap = Some((kind, others, now));
        ModAction::ReleasedTap {
            kind,
            physical: physical_name(physical),
            others,
            deadline: now + window,
        }
    }

    pub(crate) fn take_expired(&mut self, now: Instant) -> Option<PendingSingle> {
        let ready = self.pending.as_ref().is_some_and(|p| now >= p.deadline);
        if ready {
            self.last_tap = None;
            self.pending.take()
        } else {
            None
        }
    }
}

fn mod_variants(kind: ModKind, physical: &str, mods: Mods) -> Vec<Chord> {
    vec![Chord::new(physical, mods), Chord::new(kind.name(), mods)]
}

fn is_pair_chain(b: &Binding, kind: ModKind, physical: &str, others: Mods) -> bool {
    if !b.table.is_empty() || b.chords.len() != 2 {
        return false;
    }
    let single = mod_variants(kind, physical, others);
    let pair = mod_variants(kind, physical, kind.with_flag(others));
    single.contains(&b.chords[0]) && (single.contains(&b.chords[1]) || pair.contains(&b.chords[1]))
}

impl View {
    pub(crate) fn handle_mod_key(
        &mut self,
        event: &KeyEvent,
        key: &Key,
        text: Option<&str>,
        kind: ModKind,
    ) {
        let win = Duration::from_millis(self.config.tuning.double_alt);
        let action = self.mod_tracker.on_event(
            event.physical_key,
            kind,
            event.state.is_pressed(),
            event.repeat,
            Instant::now(),
            win,
        );
        self.apply_mod_action(event, key, text, action);
    }

    fn apply_mod_action(
        &mut self,
        event: &KeyEvent,
        key: &Key,
        text: Option<&str>,
        action: ModAction,
    ) {
        if !event.state.is_pressed() {
            return self.apply_mod_release(event, key, text, action);
        }
        if !matches!(key, Key::Named(NamedKey::Alt)) {
            self.assist.other_key();
        }
        if matches!(self.mode, Mode::Rebind(_)) {
            if let ModAction::PairPress { kind, others, .. } = action {
                self.finish_mod_rebind(kind, kind.with_flag(others));
            }
            return;
        }
        self.handle_mod_press(event, key, text, action);
    }

    fn apply_mod_release(
        &mut self,
        event: &KeyEvent,
        key: &Key,
        text: Option<&str>,
        action: ModAction,
    ) {
        if let ModAction::ReleasedTap {
            kind,
            physical,
            others,
            deadline,
        } = action
        {
            self.on_mod_release_tap(PendingSingle {
                kind,
                physical,
                others,
                deadline,
            });
        }
        if matches!(self.mode, Mode::Normal)
            && let Some(bytes) = self.program_bytes(event, key, text)
        {
            self.type_bytes(bytes);
        }
    }

    fn handle_mod_press(
        &mut self,
        event: &KeyEvent,
        key: &Key,
        text: Option<&str>,
        action: ModAction,
    ) {
        if self.hot_key_hook(event, key, text) {
            return self.render_status();
        }
        if let ModAction::PairPress {
            kind,
            physical,
            others,
        } = action
            && self.trigger_mod_pair(kind, &physical, others)
        {
            return self.render_status();
        }
        if matches!(self.mode, Mode::Normal)
            && let Some(bytes) = self.program_bytes(event, key, text)
        {
            return self.type_bytes(bytes);
        }
        self.maybe_double_alt(key);
    }

    fn finish_mod_rebind(&mut self, kind: ModKind, mods: Mods) {
        let Mode::Rebind(action) = std::mem::take(&mut self.mode) else {
            return;
        };
        let pair = (kind.name().to_owned(), binds::mods_text(mods));
        self.save_bind(&action, Some(pair));
    }

    fn on_mod_release_tap(&mut self, tap: PendingSingle) {
        if matches!(self.mode, Mode::Rebind(_)) {
            self.mod_tracker.pending = Some(tap);
            self.window.request_redraw();
            return;
        }
        if !matches!(self.mode, Mode::Normal) {
            return;
        }
        if !self.has_single_mod_bind(tap.kind, &tap.physical, tap.others) {
            return;
        }
        if self.has_pair_mod_bind(tap.kind, &tap.physical, tap.others) {
            self.mod_tracker.pending = Some(tap);
        } else {
            self.trigger_mod_single(tap);
        }
    }

    pub(crate) fn tick_mod_tap(&mut self, now: Instant) -> Option<Instant> {
        if let Some(done) = self.mod_tracker.take_expired(now) {
            match self.mode {
                Mode::Rebind(_) => self.finish_mod_rebind(done.kind, done.others),
                Mode::Normal => self.trigger_mod_single(done),
                _ => {}
            }
        }
        if self
            .mod_tracker
            .pending_rebind
            .as_ref()
            .is_some_and(|p| now >= p.deadline)
            && let Some(done) = self.mod_tracker.pending_rebind.take()
            && let Mode::Rebind(action) = std::mem::take(&mut self.mode)
        {
            self.save_bind(&action, Some(done.pair));
        }
        [
            self.mod_tracker.pending.as_ref().map(|p| p.deadline),
            self.mod_tracker.pending_rebind.as_ref().map(|p| p.deadline),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn has_single_mod_bind(&self, kind: ModKind, physical: &str, others: Mods) -> bool {
        let pressed = mod_variants(kind, physical, others);
        self.has_plugin_key(&pressed)
            || matches!(
                self.keymap.find(&self.config.keys, &pressed),
                Found::Binding(_)
            )
    }

    fn has_pair_mod_bind(&self, kind: ModKind, physical: &str, others: Mods) -> bool {
        let pair = mod_variants(kind, physical, kind.with_flag(others));
        self.has_plugin_key(&pair)
            || matches!(
                self.keymap.find(&self.config.keys, &pair),
                Found::Binding(_)
            )
            || self
                .config
                .keys
                .iter()
                .any(|b| is_pair_chain(b, kind, physical, others))
    }

    fn trigger_mod_single(&mut self, tap: PendingSingle) {
        let pressed = mod_variants(tap.kind, &tap.physical, tap.others);
        if self.plugin_key(&pressed) {
            return self.render_status();
        }
        if let Found::Binding(b) = self.keymap.find(&self.config.keys, &pressed) {
            let b = b.clone();
            self.run_binding(&b);
            self.render_status();
        }
    }

    fn trigger_mod_pair(&mut self, kind: ModKind, physical: &str, others: Mods) -> bool {
        let pair = mod_variants(kind, physical, kind.with_flag(others));
        if self.plugin_key(&pair) {
            return true;
        }
        if let Found::Binding(b) = self.keymap.find(&self.config.keys, &pair) {
            let b = b.clone();
            return self.run_binding(&b);
        }
        let chain = self
            .config
            .keys
            .iter()
            .find(|b| is_pair_chain(b, kind, physical, others))
            .cloned();
        chain.is_some_and(|b| self.run_binding(&b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode;

    const WIN: Duration = Duration::from_millis(350);

    fn tap(tr: &mut ModTracker, pk: PhysicalKey, down: bool, t: Instant) -> ModAction {
        tr.on_event(pk, ModKind::Shift, down, false, t, WIN)
    }

    #[test]
    fn detects_left_plus_right() {
        let (mut tr, t0) = (ModTracker::default(), Instant::now());
        let l = PhysicalKey::Code(KeyCode::ShiftLeft);
        let r = PhysicalKey::Code(KeyCode::ShiftRight);
        assert_eq!(tap(&mut tr, l, true, t0), ModAction::None);
        assert!(matches!(
            tap(&mut tr, r, true, t0),
            ModAction::PairPress { .. }
        ));
    }

    #[test]
    fn detects_double_tap() {
        let (mut tr, t0) = (ModTracker::default(), Instant::now());
        let l = PhysicalKey::Code(KeyCode::ShiftLeft);
        assert_eq!(tap(&mut tr, l, true, t0), ModAction::None);
        assert!(matches!(
            tap(&mut tr, l, false, t0),
            ModAction::ReleasedTap { .. }
        ));
        let t2 = t0 + Duration::from_millis(120);
        assert!(matches!(
            tap(&mut tr, l, true, t2),
            ModAction::PairPress { .. }
        ));
    }

    #[test]
    fn non_modifier_and_repeat_prevent_tap() {
        let mut tr = ModTracker::default();
        let t0 = Instant::now();
        let l = PhysicalKey::Code(KeyCode::ShiftLeft);
        tr.on_event(l, ModKind::Shift, true, false, t0, WIN);
        tr.on_non_modifier();
        assert_eq!(
            tr.on_event(l, ModKind::Shift, false, false, t0, WIN),
            ModAction::None
        );
        tr.on_event(l, ModKind::Shift, true, false, t0, WIN);
        tr.on_event(l, ModKind::Shift, true, true, t0, WIN);
        assert_eq!(
            tr.on_event(l, ModKind::Shift, false, false, t0, WIN),
            ModAction::None
        );
    }
}

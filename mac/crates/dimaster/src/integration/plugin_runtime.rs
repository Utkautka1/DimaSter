//! Плагины в живом окне: клавиши, таймеры, настройки, горячие хуки и правила вывода.

use std::time::{Duration, Instant};

use crate::platform::{Key, KeyEvent};
use dimaster_config::{
    CellPatch, Chord, Effect, InputDecision, KeyDecision, KeyHookEvent, OutputRule,
};
use dimaster_i18n::t;
use dimaster_render::CellOverride;
use regex::Regex;

use crate::app::view::View;
use crate::storage::settings;

#[derive(Debug)]
struct Timer {
    due: Instant,
    period: Duration,
    index: usize,
}

/// Привязки, расписание, настройки и активные правила плагинов.
#[derive(Debug, Default)]
pub(crate) struct Hooks {
    keys: Vec<Chord>,
    timers: Vec<Timer>,
    pub(crate) overrides: Vec<String>,
    pub(crate) output_rules: Vec<(OutputRule, Option<Regex>)>,
    pub(crate) last_output_line: u64,
}

fn remember(overrides: &mut Vec<String>, literal: String) {
    overrides.retain(|old| *old != literal);
    overrides.push(literal);
    if overrides.len() > dimaster_limits::PLUGIN_OVERRIDES.size() {
        overrides.remove(0);
    }
}

fn to_render_override(p: CellPatch) -> CellOverride {
    CellOverride {
        row: p.row,
        col: p.col,
        len: p.len,
        fg: p.fg,
        bg: p.bg,
        ch: p.ch,
        bold: p.bold,
        italic: p.italic,
        underline: p.underline,
        dim: p.dim,
        reverse: p.reverse,
    }
}

fn rule_to_override(rule: &OutputRule, row_idx: usize, col: usize, len: usize) -> CellOverride {
    CellOverride {
        row: row_idx,
        col,
        len: len.max(1),
        fg: rule.fg,
        bg: rule.bg,
        bold: rule.bold.then_some(true),
        underline: rule.underline.then_some(true),
        ..CellOverride::default()
    }
}

fn match_row_rules(
    rules: &[(OutputRule, Option<Regex>)],
    row_idx: usize,
    text: &str,
    out: &mut Vec<CellOverride>,
) {
    for (rule, re) in rules {
        if rule.fg.is_none() && rule.bg.is_none() && !rule.bold && !rule.underline {
            continue;
        }
        let Some(re) = re else { continue };
        for m in re.find_iter(text).take(64) {
            let col = text[..m.start()].chars().count();
            let len = text[m.start()..m.end()].chars().count();
            out.push(rule_to_override(rule, row_idx, col, len));
        }
    }
}

fn format_key_name(key: &Key) -> String {
    match key {
        Key::Named(n) => format!("{n:?}").to_lowercase(),
        Key::Character(c) => c.to_string(),
        _ => String::new(),
    }
}

impl View {
    pub(crate) fn collect_hooks(&mut self) {
        let Some(plugins) = &self.plugins else { return };
        let now = Instant::now();
        self.hooks.keys = plugins.keys();
        let periods = plugins.timers().into_iter().enumerate();
        self.hooks.timers = periods
            .map(|(index, seconds)| {
                let period = Duration::from_secs_f64(seconds.clamp(1.0, 86_400.0));
                Timer {
                    due: now + period,
                    period,
                    index,
                }
            })
            .collect();
    }

    pub(crate) fn has_plugin_key(&self, pressed: &[Chord]) -> bool {
        self.hooks.keys.iter().any(|k| pressed.contains(k))
    }

    pub(crate) fn plugin_key(&mut self, pressed: &[Chord]) -> bool {
        let found = pressed
            .iter()
            .find_map(|chord| self.hooks.keys.iter().position(|k| k == chord));
        let Some(index) = found else { return false };
        let snap = self.full_snapshot();
        let Some(plugins) = &self.plugins else {
            return false;
        };
        let (consumed, effects) = plugins.key(index, snap);
        self.apply_effects(effects);
        consumed
    }

    /// Синхронный перехват клавиши на потоке окна через `dimaster.on_key`.
    pub(crate) fn hot_key_hook(&mut self, event: &KeyEvent, key: &Key, text: Option<&str>) -> bool {
        if self.plugins.is_none() {
            return false;
        }
        let hook_ev = KeyHookEvent {
            key: format_key_name(key),
            text: text.map(str::to_owned),
            chord: format_key_name(&event.logical_key),
            shift: self.modifiers.shift_key(),
            ctrl: self.modifiers.control_key(),
            alt: self.modifiers.alt_key(),
            super_key: self.modifiers.super_key(),
            repeat: event.repeat,
        };
        let snap = self.plugin_snapshot();
        let Some(plugins) = &self.plugins else {
            return false;
        };
        let (decision, effects) = plugins.key_event(&hook_ev, snap);
        self.apply_effects(effects);
        self.apply_key_decision(decision)
    }

    fn apply_key_decision(&mut self, decision: KeyDecision) -> bool {
        match decision {
            KeyDecision::Pass => false,
            KeyDecision::Consume => true,
            KeyDecision::Send(text) => {
                self.type_bytes(text.into_bytes());
                true
            }
            KeyDecision::Action(name) => {
                self.perform_named_action(&name);
                true
            }
        }
    }

    /// Синхронный перехват текста перед отправкой/вставкой через `dimaster.on_input`.
    pub(crate) fn hot_input_hook(&mut self, text: &str, source: &str) -> Option<String> {
        let Some(_) = &self.plugins else {
            return Some(text.to_owned());
        };
        let snap = self.plugin_snapshot();
        let (decision, effects) = self.plugins.as_ref()?.input_text(text, source, snap);
        self.apply_effects(effects);
        match decision {
            InputDecision::Pass => Some(text.to_owned()),
            InputDecision::Cancel => None,
            InputDecision::Replace(new_text) => Some(new_text),
        }
    }

    /// Собирает оверлеи ячеек из правил вывода и `dimaster.on_cells`.
    pub(crate) fn collect_cell_overrides(&self) -> Vec<CellOverride> {
        let mut out = Vec::new();
        if !self.hooks.output_rules.is_empty() {
            let visible = self.term.screen().rows();
            for (idx, row) in visible.iter().enumerate() {
                let text: String = row.cells.iter().map(|c| c.ch).collect();
                match_row_rules(&self.hooks.output_rules, idx, text.trim_end(), &mut out);
            }
        }
        if let Some(plugins) = &self.plugins {
            let dirty: Vec<usize> = (0..self.term.screen().rows().len()).collect();
            let snap = self.cell_snapshot();
            for p in plugins.cell_patches(&dirty, snap) {
                out.push(to_render_override(p));
            }
        }
        out
    }

    /// Обрабатывает новые строки вывода правилами `output_rules` и событием `output`.
    pub(crate) fn eval_output_hooks(&mut self) {
        let end = self.term.line_range().end;
        if self.hooks.output_rules.is_empty() && self.plugins.is_none() {
            self.hooks.last_output_line = end;
            return;
        }
        let from = self
            .hooks
            .last_output_line
            .max(self.term.line_range().start);
        if end <= from {
            return;
        }
        let max_scan = from.saturating_add(64).min(end);
        self.hooks.last_output_line = end;
        for line_no in from..max_scan {
            let Some(text) = self.term.line(line_no).map(|r| r.text()) else {
                continue;
            };
            let trimmed = text.trim_end();
            if !trimmed.is_empty() {
                self.trigger_rule_actions(trimmed);
                self.emit("output", trimmed);
            }
        }
    }

    fn trigger_rule_actions(&mut self, line: &str) {
        let rules = self.hooks.output_rules.clone();
        for (rule, re) in rules {
            if !re.as_ref().is_some_and(|r| r.is_match(line)) {
                continue;
            }
            if let Some(title) = &rule.notify {
                crate::integration::desktop::notify(title, line);
            }
            if let Some(action) = &rule.action {
                self.perform_named_action(action);
            }
            if let Some(event) = &rule.event {
                self.emit(event, line);
            }
        }
    }

    pub(crate) fn run_timers(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let mut due = Vec::new();
        for timer in self.hooks.timers.iter_mut().filter(|t| t.due <= now) {
            timer.due = now + timer.period;
            due.push(timer.index);
        }
        for index in due {
            let snap = self.full_snapshot();
            let Some(plugins) = &self.plugins else { break };
            let effects = plugins.tick(index, snap);
            self.apply_effects(effects);
        }
        self.hooks.timers.iter().map(|t| t.due).min()
    }

    pub(crate) fn plugin_command(&mut self, command: &str, exit: i32, seconds: f64) {
        let snap = self.full_snapshot();
        let Some(plugins) = &self.plugins else { return };
        let effects = plugins.command_finished(command, exit, seconds, snap);
        self.apply_effects(effects);
    }

    /// Устанавливает скомпилированные правила вывода.
    pub(crate) fn set_output_rules(&mut self, rules: Vec<OutputRule>) {
        self.hooks.output_rules = rules
            .into_iter()
            .map(|r| {
                let re = Regex::new(&r.pattern).ok();
                (r, re)
            })
            .collect();
    }

    pub(crate) fn plugin_settings(&mut self, effect: Effect) {
        let mut overrides = self.hooks.overrides.clone();
        match effect {
            Effect::Set(literal) => remember(&mut overrides, literal),
            Effect::Reset => overrides.clear(),
            _ => return,
        }
        match settings::read_with(&overrides) {
            Ok(config) => {
                self.hooks.overrides = overrides;
                if config != self.config {
                    self.apply(config);
                }
            }
            Err(e) => log::warn!("{}", t!("Ошибка конфига: {error}", error = e)),
        }
    }
}

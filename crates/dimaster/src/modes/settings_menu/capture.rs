//! Перепривязка: ждём нажатие и записываем его вместо прежнего сочетания.

use std::time::{Duration, Instant};

use dimaster_config::Action;
use dimaster_i18n::tr;
use winit::event::KeyEvent;
use winit::keyboard::Key;

use crate::app::view::View;
use crate::input::binds;
use crate::input::mod_keys::PendingKeyRebind;
use crate::input::{is_modifier, key_name, mods};
use crate::modes::Mode;
use crate::ui::overlay::fill;

// что сделать с нажатием
enum Step {
    Cancel,
    Clear,
    Set(binds::Pair),
}

impl View {
    /// Выбранное в списке: пустое имя — сброс всех клавиш, иначе ждём сочетание.
    pub(crate) fn start_rebind(&mut self, name: String) {
        self.mod_tracker.pending = None;
        self.mod_tracker.pending_rebind = None;
        if !name.is_empty() {
            self.mode = Mode::Rebind(name);
            self.window.request_redraw();
            return;
        }
        let path = binds::path(&self.config.editing);
        let keep = self.config.editing.keep();
        let reset = path.map(|p| binds::reset(&p, keep));
        self.finish_binds(reset.transpose(), "reset", &[]);
    }

    fn step(&self, key: &Key) -> Option<Step> {
        let name = key_name(key).filter(|_| !is_modifier(key))?;
        let plain = mods(self.modifiers) == Default::default();
        let editing = &self.config.editing;
        Some(match name {
            _ if plain && name == editing.cancel_key => Step::Cancel,
            _ if plain && name == editing.clear_key => Step::Clear,
            _ => Step::Set((name, binds::mods_text(mods(self.modifiers)))),
        })
    }

    /// Нажатие обычной клавиши в режиме перепривязки: двойной тап ловится сразу.
    pub(crate) fn capture_bind(&mut self, event: &KeyEvent, key: &Key) {
        let Mode::Rebind(action) = std::mem::take(&mut self.mode) else {
            return;
        };
        let Some(step) = self.step(key) else {
            self.mode = Mode::Rebind(action);
            return;
        };
        match step {
            Step::Cancel => {
                self.mod_tracker.pending_rebind = None;
                self.notify(tr(self.config.editing.label("cancelled")));
            }
            Step::Clear => {
                self.mod_tracker.pending_rebind = None;
                self.save_bind(&action, None);
            }
            Step::Set(pair) if !event.repeat => self.capture_pair_or_wait(action, pair),
            Step::Set(_) => self.mode = Mode::Rebind(action),
        }
    }

    fn capture_pair_or_wait(&mut self, action: String, pair: binds::Pair) {
        let now = Instant::now();
        let win = Duration::from_millis(self.config.tuning.double_alt);
        if let Some(prev) = self.mod_tracker.pending_rebind.take()
            && prev.pair == pair
            && now < prev.deadline
        {
            let spec = binds::chord_spec(&pair.0, &pair.1);
            return self.save_bind(&action, Some((format!("{spec}>{spec}"), String::new())));
        }
        self.mod_tracker.pending_rebind = Some(PendingKeyRebind {
            pair,
            deadline: now + win,
        });
        self.mode = Mode::Rebind(action);
        self.window.request_redraw();
    }

    pub(crate) fn save_bind(&mut self, name: &str, new: Option<binds::Pair>) {
        let old = Action::parse(name)
            .map(|a| binds::chords_of(&self.config.keys, &a))
            .unwrap_or_default();
        let written = binds::path(&self.config.editing)
            .map(|path| binds::rebind(&path, self.config.editing.keep(), name, &old, new.as_ref()));
        let label = new.as_ref().map(|(k, m)| binds::label(k, m));
        let title = self.action_title(name);
        let (key, template) = match label {
            Some(label) => (label, "bound"),
            None => (String::new(), "cleared"),
        };
        let values = [("key", key.as_str()), ("action", title.as_str())];
        self.finish_binds(written.transpose(), template, &values);
    }

    // файл записан — применяем сразу; ошибка записи показывается плашкой
    fn finish_binds(
        &mut self,
        written: std::io::Result<Option<()>>,
        template: &str,
        values: &[(&str, &str)],
    ) {
        match written {
            Ok(_) => {
                self.reload();
                let text = fill(&tr(self.config.editing.label(template)), values);
                self.notify(text);
            }
            Err(e) => self.notify(e.to_string()),
        }
    }
}

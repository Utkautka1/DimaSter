//! Подсказка на время ожидания нового сочетания: что меняем, что сейчас и
//! какие клавиши делают что.

use dimaster_i18n::tr;

use crate::app::view::View;
use crate::input::binds;
use crate::modes::Mode;
use crate::ui::overlay::{Drawn, fill};
use dimaster_config::Action;

impl View {
    // действующие сочетания действия, как их видит человек
    fn current_keys(&self, name: &str) -> String {
        let chords = Action::parse(name).map(|a| binds::chords_of(&self.config.keys, &a));
        let shown: Vec<String> = chords
            .unwrap_or_default()
            .iter()
            .map(|(k, m)| binds::label(k, m))
            .collect();
        match shown.is_empty() {
            true => tr(self.config.editing.label("unbound")),
            false => shown.join(", "),
        }
    }

    fn pending_rebind_hint(&self) -> Option<String> {
        let label = self
            .mod_tracker
            .pending
            .as_ref()
            .map(|p| binds::label(p.kind.name(), &binds::mods_text(p.others)))
            .or_else(|| {
                self.mod_tracker
                    .pending_rebind
                    .as_ref()
                    .map(|p| binds::label(&p.pair.0, &p.pair.1))
            })?;
        Some(format!(
            " {label}: {}",
            tr("ещё раз — пара, пауза — одиночное")
        ))
    }

    fn rebind_lines(&self, name: &str) -> Vec<String> {
        let editing = &self.config.editing;
        let now = fill(
            &tr(editing.label("capture_now")),
            &[("keys", &self.current_keys(name))],
        );
        let mut lines = vec![
            format!(" {}", self.action_title(name)),
            format!(" {now}"),
            String::new(),
            format!(" {}", tr(editing.label("capture"))),
        ];
        lines.extend(self.pending_rebind_hint());
        lines
    }

    pub(crate) fn rebind_panel(&self) -> Drawn {
        let Mode::Rebind(name) = &self.mode else {
            return Drawn::default();
        };
        let lines = self.rebind_lines(name);
        let widest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        let width = self.window.inner_size().width / self.fonts.metrics().cell_width;
        let columns = (widest + 4).min(width as usize);
        let shown: Vec<(String, bool)> = lines.into_iter().map(|l| (l, false)).collect();
        let at = self.centered_panel(columns, shown.len());
        self.panel(at, columns, &shown)
    }
}

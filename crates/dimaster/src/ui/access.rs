//! Связь окна с экранными дикторами: публикует содержимое терминала через `accesskit_unix`.

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, TreeUpdate};
use accesskit_unix::Adapter;
use dimaster_access::{Snapshot, tree};
use dimaster_i18n::tr;

use crate::app::Wake;
use crate::app::view::View;
use crate::platform::{EventLoopProxy, Window, WindowEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccessEvent {
    InitialTreeRequested,
}

struct Activation {
    proxy: EventLoopProxy<Wake>,
}

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let _ = self
            .proxy
            .send_event(Wake::Access(AccessEvent::InitialTreeRequested));
        None
    }
}

struct Actions;
impl ActionHandler for Actions {
    fn do_action(&mut self, _request: ActionRequest) {}
}

struct Deactivation;
impl DeactivationHandler for Deactivation {
    fn deactivate_accessibility(&mut self) {}
}

/// Адаптер окна и то, что диктору уже сообщено.
pub(crate) struct Access {
    adapter: Adapter,
    published_scroll: usize,
}

impl Access {
    pub(crate) fn with_proxy(proxy: EventLoopProxy<Wake>) -> Self {
        let adapter = Adapter::new(Activation { proxy }, Actions, Deactivation);
        Self {
            adapter,
            published_scroll: 0,
        }
    }

    pub(crate) fn process(&mut self, _window: &Window, event: &WindowEvent) {
        if let WindowEvent::Focused(focused) = *event {
            self.adapter.update_window_focus_state(focused);
        }
    }
}

impl View {
    fn access_snapshot(&self) -> Snapshot {
        let first = self.term.visible_line(self.scroll);
        let count = self.term.screen().rows().len() as u64;
        let rows = (first..first + count)
            .map(|line| self.term.line(line).map(|r| r.text()).unwrap_or_default())
            .collect();
        let cursor = self.term.cursor();
        Snapshot {
            title: "DimaSter".to_owned(),
            label: tr("Терминал").to_owned(),
            rows,
            cursor: if self.scroll == 0 {
                (cursor.row, cursor.col)
            } else {
                (0, 0)
            },
        }
    }

    /// Отдаёт диктору текущий экран, если тот запущен.
    pub(crate) fn publish_access(&mut self) {
        if self.access.is_none() {
            return;
        }
        let snapshot = self.access_snapshot();
        let scroll = self.scroll;
        let Some(access) = &mut self.access else {
            return;
        };
        access.published_scroll = scroll;
        access.adapter.update_if_active(|| tree(&snapshot));
    }

    /// Прокрутка истории не приходит как вывод, поэтому проверяется на кадре.
    pub(crate) fn publish_access_if_scrolled(&mut self) {
        if self.access_scroll_changed() {
            self.publish_access();
        }
    }

    pub(crate) fn access_scroll_changed(&self) -> bool {
        self.access
            .as_ref()
            .is_some_and(|a| a.published_scroll != self.scroll)
    }
}

impl View {
    /// Событие окна идёт адаптеру до обработки приложением.
    pub(crate) fn access_window_event(&mut self, event: &WindowEvent) {
        if let Some(access) = &mut self.access {
            access.process(&self.window, event);
        }
    }

    /// Диктор запустился или просит действие.
    pub(crate) fn access_event(&mut self, event: &AccessEvent) {
        if *event == AccessEvent::InitialTreeRequested {
            self.publish_access();
        }
    }
}

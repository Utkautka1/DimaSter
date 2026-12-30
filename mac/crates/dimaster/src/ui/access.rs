//! Связь окна с экранными дикторами: публикует содержимое терминала через `accesskit_unix`
//! на Linux и безопасную заглушку на остальных ОС до подключения нативного `NSView`-моста.

#[cfg(target_os = "linux")]
use accesskit::{ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, TreeUpdate};
#[cfg(target_os = "linux")]
use accesskit_unix::Adapter;
#[cfg(target_os = "linux")]
use dimaster_access::{Snapshot, tree};
#[cfg(target_os = "linux")]
use dimaster_i18n::tr;

use crate::app::Wake;
use crate::app::view::View;
use crate::platform::{EventLoopProxy, Window, WindowEvent};

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccessEvent {
    InitialTreeRequested,
}

#[cfg(target_os = "linux")]
struct Activation {
    proxy: EventLoopProxy<Wake>,
}

#[cfg(target_os = "linux")]
impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let _ = self
            .proxy
            .send_event(Wake::Access(AccessEvent::InitialTreeRequested));
        None
    }
}

#[cfg(target_os = "linux")]
struct Actions;
#[cfg(target_os = "linux")]
impl ActionHandler for Actions {
    fn do_action(&mut self, _request: ActionRequest) {}
}

#[cfg(target_os = "linux")]
struct Deactivation;
#[cfg(target_os = "linux")]
impl DeactivationHandler for Deactivation {
    fn deactivate_accessibility(&mut self) {}
}

/// Адаптер окна и то, что диктору уже сообщено.
pub(crate) struct Access {
    #[cfg(target_os = "linux")]
    adapter: Adapter,
    published_scroll: usize,
}

impl Access {
    pub(crate) fn with_proxy(proxy: EventLoopProxy<Wake>) -> Self {
        #[cfg(target_os = "linux")]
        let adapter = Adapter::new(Activation { proxy }, Actions, Deactivation);
        #[cfg(not(target_os = "linux"))]
        let _ = proxy;
        Self {
            #[cfg(target_os = "linux")]
            adapter,
            published_scroll: 0,
        }
    }

    pub(crate) fn process(&mut self, _window: &Window, event: &WindowEvent) {
        #[cfg(target_os = "linux")]
        if let WindowEvent::Focused(focused) = *event {
            self.adapter.update_window_focus_state(focused);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = event;
    }
}

impl View {
    #[cfg(target_os = "linux")]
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
        #[cfg(target_os = "linux")]
        let snapshot = self.access_snapshot();
        let scroll = self.scroll;
        let Some(access) = &mut self.access else {
            return;
        };
        access.published_scroll = scroll;
        #[cfg(target_os = "linux")]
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
    #[cfg(target_os = "linux")]
    pub(crate) fn access_event(&mut self, event: &AccessEvent) {
        if *event == AccessEvent::InitialTreeRequested {
            self.publish_access();
        }
    }
}

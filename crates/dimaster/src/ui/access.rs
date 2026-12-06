//! Связь окна с экранными дикторами: публикует содержимое терминала.
//!
//! Адаптер просит дерево, только когда диктор запущен (Orca и подобные), —
//! иначе `update_if_active` не вызывает сборку и накладных расходов нет.
//! Дерево обновляется после вывода shell и при прокрутке истории, а не на
//! каждом кадре анимации: курсор мигает десятки раз в секунду, диктору это не
//! нужно.

use accesskit_winit::Adapter;
use dimaster_access::{Snapshot, tree};
use dimaster_i18n::tr;
use winit::event::WindowEvent;
use winit::window::Window;

use crate::app::view::View;

/// Адаптер окна и то, что диктору уже сообщено.
pub(crate) struct Access {
    adapter: Adapter,
    // на какой отметке истории построено последнее дерево
    published_scroll: usize,
}

impl Access {
    pub(crate) fn new(adapter: Adapter) -> Self {
        Self {
            adapter,
            published_scroll: 0,
        }
    }

    pub(crate) fn process(&mut self, window: &Window, event: &WindowEvent) {
        self.adapter.process_event(window, event);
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
            // в истории курсора нет: диктору он указывает на начало экрана
            cursor: if self.scroll == 0 {
                (cursor.row, cursor.col)
            } else {
                (0, 0)
            },
        }
    }

    /// Отдаёт диктору текущий экран, если тот запущен.
    pub(crate) fn publish_access(&mut self) {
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
        let moved = self
            .access
            .as_ref()
            .is_some_and(|a| a.published_scroll != self.scroll);
        if moved {
            self.publish_access();
        }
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
    pub(crate) fn access_event(&mut self, event: &accesskit_winit::Event) {
        // действия диктора (фокус, прокрутка) терминалу не нужны: он целиком
        // управляется с клавиатуры, поэтому достаточно отдать дерево
        if event.window_event == accesskit_winit::WindowEvent::InitialTreeRequested {
            self.publish_access();
        }
    }
}

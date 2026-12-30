//! Реакция окна на просьбы программ: звонок, указатель, ход выполнения.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::platform::{CursorIcon, UserAttentionType};
use dimaster_grid::Policy;
use dimaster_i18n::t;
use dimaster_render::Rect;

use crate::app::view::View;
use crate::integration::desktop;

/// Что окно помнит о звонках.
#[derive(Debug, Default)]
pub(crate) struct Ringer {
    heard: u64,
    pub(crate) since: Option<Instant>,
}

impl View {
    pub(crate) fn policy(&self) -> Policy {
        let programs = self.config.programs;
        Policy {
            title: programs.title,
            colors: programs.colors,
            cursor_shape: programs.cursor_shape,
            pointer_shape: programs.pointer_shape,
            progress: programs.progress,
            notifications: programs.notifications,
        }
    }

    /// Замечает новые звонки в разобранном выводе.
    pub(crate) fn check_bell(&mut self) {
        let bells = self.term.bells();
        let quiet = self
            .ringer
            .since
            .is_some_and(|t| t.elapsed() < dimaster_limits::BELL_QUIET_MS.millis());
        if bells == self.ringer.heard || quiet {
            self.ringer.heard = bells;
            return;
        }
        self.ringer.heard = bells;
        self.ringer.since = Some(Instant::now());
        self.ring();
    }

    fn ring(&mut self) {
        let bell = &self.config.bell;
        if bell.attention && !self.focused {
            let kind = Some(UserAttentionType::Informational);
            self.window.request_user_attention(kind);
        }
        if bell.notify && !self.focused {
            desktop::notify("DimaSter", self.term.title());
        }
        if let Some((program, args)) = bell.command.split_first() {
            run_detached(program, args);
        }
        self.emit("bell", "");
    }

    // вспышка рамки и полоска выполнения под заголовком
    pub(crate) fn signal_rects(&self) -> Vec<Rect> {
        let mut rects = self.progress_rect().into_iter().collect::<Vec<_>>();
        let lit = self
            .ringer
            .since
            .is_some_and(|t| t.elapsed() < Duration::from_millis(self.config.tuning.bell_flash));
        if lit && self.config.bell.flash {
            rects.extend(self.flash_frame());
        }
        rects
    }

    // четыре стороны вспышки звонка
    fn flash_frame(&self) -> [Rect; 4] {
        let size = self.window.inner_size();
        let (w, h, color) = (size.width, size.height, self.config.bell.color);
        let t = dimaster_limits::BELL_FRAME_PX.u32();
        [
            (0, 0, w, t),
            (0, h.saturating_sub(t), w, t),
            (0, 0, t, h),
            (w.saturating_sub(t), 0, t, h),
        ]
        .map(|(x, y, w, h)| self.plain_rect(x, y, (w, h), color))
    }

    fn progress_rect(&self) -> Option<Rect> {
        let progress = self.term.progress()?;
        let ansi = self.config.theme.ansi;
        // красный при ошибке, жёлтый на паузе, иначе синий
        let color = match (progress.failed, progress.paused) {
            (true, _) => ansi[1],
            (_, true) => ansi[3],
            _ => ansi[4],
        };
        let width = self.window.inner_size().width * u32::from(progress.value) / 100;
        Some(self.plain_rect(
            0,
            self.content_top(),
            (width, dimaster_limits::PROGRESS_PX.u32()),
            color,
        ))
    }

    /// Форма указателя, которую просит программа.
    pub(crate) fn program_pointer(&self) -> Option<CursorIcon> {
        self.term.pointer_shape()?.parse().ok()
    }
}

// звук и прочее запускается отдельно и не ждётся
fn run_detached(program: &str, args: &[String]) {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    match command.spawn() {
        // поток нужен только чтобы не оставить зомби
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(e) => {
            let values = (program, e.to_string());
            log::warn!(
                "{}",
                t!(
                    "Не удалось запустить {program}: {error}",
                    program = values.0,
                    error = values.1
                )
            );
        }
    }
}

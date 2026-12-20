//! Цикл на настоящем терминале: альтернативный экран, клавиши и обновление
//! по таймеру.

use std::io::{self, Write};
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::{cursor, execute, queue};

use crate::app::App;
use crate::render;

fn draw(app: &mut App, out: &mut impl Write) -> io::Result<()> {
    let (width, height) = terminal::size()?;
    let lines = render::frame(app, width.into(), height.into());
    out.write_all(b"\x1b[?2026h")?;
    for (row, line) in (0..height).zip(&lines) {
        queue!(out, cursor::MoveTo(0, row))?;
        // очистка после строки во всю ширину стёрла бы последний знак
        write!(out, "\x1b[K{line}")?;
    }
    out.write_all(b"\x1b[?2026l")?;
    out.flush()
}

fn work(app: &mut App, out: &mut impl Write) -> io::Result<()> {
    // первый прирост нужен быстро, иначе везде нули
    let first = (app.config.size("first_interval_ms") as u64).clamp(100, 60_000);
    let mut interval = Duration::from_millis(first);
    while !app.done {
        draw(app, out)?;
        if event::poll(interval.saturating_sub(app.taken.elapsed()))? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => app.press(key),
                _ => {}
            }
        }
        if app.taken.elapsed() >= interval {
            match app.flags.paused {
                true => app.taken = std::time::Instant::now(),
                false => app.refresh(),
            }
            interval = Duration::from_millis(app.config.interval_ms);
        }
    }
    Ok(())
}

struct RawGuard;

impl Drop for RawGuard {
    fn drop(&mut self) {
        let mut out = io::stdout();
        let _ = execute!(out, cursor::Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

/// Показывает монитор до выхода; терминал восстанавливается и после паники или ошибки.
pub fn run(mut app: App) -> io::Result<()> {
    let mut out = io::stdout().lock();
    terminal::enable_raw_mode()?;
    let _guard = RawGuard;
    execute!(out, EnterAlternateScreen, cursor::Hide)?;
    work(&mut app, &mut out)
}

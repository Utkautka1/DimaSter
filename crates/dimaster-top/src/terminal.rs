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
    let mut interval = Duration::from_millis(500);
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

/// Показывает монитор до выхода; терминал восстанавливается и после ошибки.
pub fn run(mut app: App) -> io::Result<()> {
    let mut out = io::stdout().lock();
    terminal::enable_raw_mode()?;
    let entered = execute!(out, EnterAlternateScreen, cursor::Hide);
    let result = entered.and_then(|()| work(&mut app, &mut out));
    let restored = execute!(out, cursor::Show, LeaveAlternateScreen);
    terminal::disable_raw_mode()?;
    result.and(restored)
}

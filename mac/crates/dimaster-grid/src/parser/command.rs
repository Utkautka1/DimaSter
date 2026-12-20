//! Учёт команд по меткам shell (OSC 133 и 633;E): результат, длительность,
//! снимок вывода и подсказка под строкой команды.

use dimaster_i18n::tr;
use std::collections::VecDeque;
use std::ops::Range;
use std::time::{Duration, Instant};

use crate::terminal::{State, Terminal};
use crate::untrusted::clean;
use crate::{Color, PromptMark, Style};

// сколько команд и строк вывода каждой хранится в памяти окна
const HISTORY: usize = 100;
const SNAPSHOT_LINES: usize = 200;

/// Подсказки под командой; пустая строка отключает. По умолчанию выключено всё.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SmartOptions {
    /// Подсказка для успешно завершившейся команды без вывода.
    pub ok: String,
    /// Подсказка для команды поиска, не нашедшей совпадений.
    pub empty: String,
    /// Показывать подсказку с расшифровкой при ненулевом коде возврата.
    pub errors: bool,
    /// Программы поиска: «пусто» для них значит «ничего не найдено».
    pub search_tools: Vec<String>,
    /// На каждом приглашении (OSC 133;A) сбрасывать режимы, оставленные программой.
    pub reset_on_prompt: bool,
}

/// Завершившаяся команда.
#[derive(Debug, Clone)]
pub struct Finished {
    /// Текст выполненной команды.
    pub command: String,
    /// Код возврата процесса.
    pub exit: i32,
    /// Длительность выполнения команды.
    pub duration: Duration,
    /// Последние строки вывода.
    pub output: Vec<String>,
}

#[derive(Debug)]
struct Running {
    command: String,
    // постоянный номер первой строки вывода
    line: u64,
    started: Instant,
    full_screen: bool,
}

/// Состояние учёта команд.
#[derive(Debug, Default)]
pub(crate) struct Commands {
    pub(crate) options: SmartOptions,
    typed: String,
    pub(crate) input_start: Option<(u64, usize)>,
    running: Option<Running>,
    pub(crate) history: VecDeque<Finished>,
    // сколько команд завершилось всего: по нему окно замечает новые
    pub(crate) completed: u64,
    // команды и строки вывода; `None` — стандартные
    pub(crate) limits: Option<(usize, usize)>,
}

impl Commands {
    fn limits(&self) -> (usize, usize) {
        self.limits.unwrap_or((HISTORY, SNAPSHOT_LINES))
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
    }
}

/// Расшифровка кода возврата.
pub fn describe_exit(code: i32) -> String {
    let text = match code {
        1 => "общая ошибка",
        2 => "ошибка (часто — неверные аргументы)",
        126 => "нет прав на запуск",
        127 => "команда не найдена",
        130 => "SIGINT — прервано",
        131 => "SIGQUIT",
        132 => "SIGILL — недопустимая инструкция",
        134 => "SIGABRT — аварийное завершение",
        135 => "SIGBUS — ошибка шины",
        136 => "SIGFPE — ошибка вычисления",
        137 => "SIGKILL — убит (возможно, нехватка памяти)",
        139 => "SIGSEGV — ошибка сегментации",
        141 => "SIGPIPE — разорван конвейер",
        143 => "SIGTERM — завершён",
        _ => "ошибка",
    };
    tr(text)
}

impl SmartOptions {
    // текст подсказки и её цвет в палитре ANSI
    fn hint(&self, command: &str, exit: i32, silent: bool) -> Option<(String, u8)> {
        let program = command.split_whitespace().next().unwrap_or_default();
        let search = self.search_tools.iter().any(|t| t == program);
        // grep без совпадений возвращает 1, но это не ошибка
        if silent && search && exit <= 1 {
            return (!self.empty.is_empty()).then(|| (tr(&self.empty), 3));
        }
        match exit {
            0 if silent && !self.ok.is_empty() => Some((self.ok.clone(), 2)),
            _ if exit != 0 && self.errors && silent => {
                Some((format!("✗ {exit}: {}", describe_exit(exit)), 1))
            }
            _ => None,
        }
    }
}

impl State {
    fn cursor_line(&self) -> u64 {
        self.screen.evicted + (self.screen.history.len() + self.cursor.row) as u64
    }

    pub(crate) fn command_typed(&mut self, text: &str) {
        self.commands.typed = clean(text);
    }

    pub(crate) fn command_started(&mut self) {
        self.commands.input_start = None;
        let command = std::mem::take(&mut self.commands.typed);
        let line = self.cursor_line();
        let started = Instant::now();
        self.commands.running = Some(Running {
            command,
            line,
            started,
            full_screen: false,
        });
    }

    pub(crate) fn entered_full_screen(&mut self) {
        self.commands.input_start = None;
        if let Some(running) = &mut self.commands.running {
            running.full_screen = true;
        }
    }

    // строки вывода команды, начавшейся на `from`
    fn output_since(&self, from: u64) -> Vec<String> {
        let end = self.cursor_line() + u64::from(self.cursor.col > 0);
        let start = from.max(end.saturating_sub(self.commands.limits().1 as u64));
        let skip = start.saturating_sub(self.screen.evicted) as usize;
        let count = end.saturating_sub(start) as usize;
        // пропуск до распаковки: иначе после команды читалась бы вся история
        let history = self.screen.history.len();
        let rows = self.screen.rows.iter().skip(skip.saturating_sub(history));
        self.screen
            .history
            .range(skip.min(history)..)
            .map(|r| r.text())
            .chain(rows.map(|r| r.text()))
            .take(count)
            .collect()
    }

    // красная метка на строке приглашения нужна полосе прокрутки
    fn mark_failed(&mut self, before: u64) {
        let at = (before.saturating_sub(self.screen.evicted)) as usize;
        let marks = self
            .screen
            .history
            .iter_mut()
            .map(|r| &mut r.mark)
            .chain(self.screen.rows.iter_mut().map(|r| &mut r.mark));
        if let Some(mark) = marks
            .take(at + 1)
            .filter(|m| **m == Some(PromptMark::Prompt))
            .last()
        {
            *mark = Some(PromptMark::Failed);
        }
    }

    /// `D` без предшествующего `C` (пустой Enter) пропускается.
    pub(crate) fn command_finished(&mut self, exit: i32) {
        let Some(running) = self.commands.running.take() else {
            return;
        };
        if self.alternate {
            return;
        }
        let output = self.output_since(running.line);
        let silent = output.iter().all(|l| l.is_empty()) && !running.full_screen;
        if exit != 0 {
            self.mark_failed(running.line);
        }
        // после `clear` курсор выше начала — подсказка была бы не к месту
        if self.cursor_line() >= running.line
            && let Some((text, color)) = self.commands.options.hint(&running.command, exit, silent)
        {
            self.print_hint(&text, color);
        }
        let duration = running.started.elapsed();
        self.remember_command(Finished {
            command: running.command,
            exit,
            duration,
            output,
        });
    }

    fn remember_command(&mut self, finished: Finished) {
        while self.commands.history.len() >= self.commands.limits().0.max(1) {
            self.commands.history.pop_front();
        }
        self.commands.history.push_back(finished);
        self.commands.completed += 1;
    }

    fn print_hint(&mut self, text: &str, color: u8) {
        if self.cursor.col > 0 {
            self.set_col(0);
            self.line_feed();
        }
        let style = self.cursor.style;
        self.cursor.style = Style {
            fg: Color::Indexed(color),
            ..Style::default()
        };
        text.chars()
            .filter(|c| !c.is_control())
            .for_each(|c| self.put(c));
        self.cursor.style = style;
        self.set_col(0);
        self.line_feed();
    }
}

impl Terminal {
    /// Диапазоны постоянных номеров строк неудачных команд, от старых к новым.
    /// Читаются только метки: распаковывать историю ради этого не нужно.
    pub fn failed_blocks(&self) -> Vec<Range<u64>> {
        let screen = self.screen();
        let marks = screen
            .history
            .iter()
            .map(|r| r.mark)
            .chain(screen.rows.iter().map(|r| r.mark));
        let mut blocks = Vec::new();
        let mut start = None;
        let mut end = screen.evicted;
        for (line, mark) in (screen.evicted..).zip(marks) {
            match mark {
                Some(PromptMark::Failed) => {
                    blocks.extend(start.take().map(|s| s..line));
                    start = Some(line);
                }
                Some(PromptMark::Prompt) => blocks.extend(start.take().map(|s| s..line)),
                _ => {}
            }
            end = line + 1;
        }
        blocks.extend(start.map(|s| s..end));
        blocks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Size;

    fn run(term: &mut Terminal, text: &str, exit: i32) {
        let stream = format!(
            "\x1b]133;A\x07$ {text}\r\n\x1b]633;E;{text}\x07\x1b]133;C\x07out\r\n\x1b]133;D;{exit}\x07"
        );
        term.advance(stream.as_bytes());
    }

    #[test]
    fn finds_only_the_failed_command_blocks() {
        let mut term = Terminal::new(Size { rows: 20, cols: 40 });
        run(&mut term, "ls", 0);
        run(&mut term, "oops", 127);
        run(&mut term, "pwd", 0);
        term.advance(b"\x1b]133;A\x07$ ");
        let blocks = term.failed_blocks();
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        assert!(blocks[0].end > blocks[0].start);
    }
}

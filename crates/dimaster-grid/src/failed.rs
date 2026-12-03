//! Блоки команд, завершившихся с ошибкой: от строки приглашения до следующего.

use std::ops::Range;

use crate::row::PromptMark;
use crate::terminal::Terminal;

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

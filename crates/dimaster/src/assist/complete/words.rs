//! Разбор набранной строки на слова с учётом кавычек и `\`. Нужен, чтобы после
//! вставленного самим меню `'мой каталог'/` оно продолжало дополнять путь.

/// Слово как набрано и как его увидит программа.
pub(super) struct Word<'a> {
    pub(super) raw: &'a str,
    pub(super) value: String,
}

#[derive(Default)]
struct Reader {
    value: String,
    quote: Option<char>,
    escaped: bool,
}

impl Reader {
    // `false` — подстановки в двойных кавычках разбирает только shell
    fn take(&mut self, c: char) -> bool {
        match self.quote {
            _ if self.escaped => {
                self.escaped = false;
                self.value.push(c);
            }
            Some(quote) if c == quote => self.quote = None,
            Some('"') if matches!(c, '$' | '`' | '\\') => return false,
            Some(_) => self.value.push(c),
            None if c == '\\' => self.escaped = true,
            None if matches!(c, '\'' | '"') => self.quote = Some(c),
            None => self.value.push(c),
        }
        true
    }

    fn between(&self, c: char) -> bool {
        c.is_whitespace() && self.quote.is_none() && !self.escaped
    }
}

/// `None`, если кавычка не закрыта или строку не разобрать без shell.
pub(super) fn split(input: &str) -> Option<Vec<Word<'_>>> {
    let mut words = Vec::new();
    let mut reader = Reader::default();
    let mut start = None;
    for (at, c) in input.char_indices().chain([(input.len(), ' ')]) {
        if !reader.between(c) {
            start.get_or_insert(at);
            if !reader.take(c) {
                return None;
            }
        } else if let Some(from) = start.take() {
            let value = std::mem::take(&mut reader.value);
            let raw = &input[from..at];
            words.push(Word { raw, value });
        }
    }
    (reader.quote.is_none() && !reader.escaped && start.is_none()).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(input: &str) -> Option<Vec<String>> {
        split(input).map(|words| words.into_iter().map(|w| w.value).collect())
    }

    #[test]
    fn reads_closed_quotes_only() {
        assert_eq!(
            values("cd 'a b'/c d\\ e \"f g\"").unwrap(),
            ["cd", "a b/c", "d e", "f g"]
        );
        assert_eq!(split("cd 'a b'/").unwrap()[1].raw, "'a b'/");
        assert!(values("cd 'a b").is_none());
        assert!(values("cd a\\").is_none());
        assert!(values("cd \"$HOME\"").is_none());
    }
}

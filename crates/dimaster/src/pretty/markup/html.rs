//! HTML и ссылки внутри Markdown: на экране остаётся только читаемый текст.
//! Убираются лишь известные теги, чтобы не съесть `Vec<u8>` и `a < b`.

const TAGS: [&str; 27] = [
    "a", "b", "br", "code", "div", "em", "h1", "h2", "h3", "h4", "i", "img", "kbd", "li", "ol",
    "p", "picture", "source", "span", "strong", "sub", "summary", "sup", "table", "td", "tr", "ul",
];

const ENTITIES: [(&str, &str); 4] = [
    ("&nbsp;", " "),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&amp;", "&"),
];

// длина тега или комментария в начале `text`
fn tag(text: &str) -> Option<usize> {
    if text.starts_with("<!--") {
        return text.find("-->").map(|end| end + 3);
    }
    let end = text.find('>')?;
    let inner = text.get(1..end)?.trim_start_matches('/');
    let name = inner.split(|c: char| !c.is_ascii_alphanumeric()).next()?;
    TAGS.contains(&name.to_ascii_lowercase().as_str())
        .then_some(end + 1)
}

// `[текст](адрес)` и `![подпись](адрес)`: длина и видимая часть
fn link(text: &str) -> Option<(usize, &str)> {
    let open = if text.starts_with('!') { 2 } else { 1 };
    if !text.get(..open)?.ends_with('[') {
        return None;
    }
    let middle = text.find("](")?;
    let label = text.get(open..middle)?;
    let end = middle + text[middle..].find(')')?;
    // значок-ссылка `[![…](…)](…)` разбирается изнутри
    (!label.contains('[')).then_some((end + 1, label))
}

// участок `кода` целиком; непарный знак кодом не считается
fn code(text: &str) -> Option<usize> {
    let inner = text.strip_prefix('`')?;
    inner.find('`').map(|end| end + 2)
}

fn strip(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        if let Some(length) = code(rest) {
            out.push_str(&rest[..length]);
            rest = &rest[length..];
        } else if let Some(length) = tag(rest).filter(|_| first == '<') {
            rest = &rest[length..];
        } else if let Some((length, label)) = link(rest) {
            out.push_str(label);
            rest = &rest[length..];
        } else if let Some((from, to)) = ENTITIES.iter().find(|e| rest.starts_with(e.0)) {
            out.push_str(to);
            rest = &rest[from.len()..];
        } else {
            out.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    out
}

/// Очищает всё, кроме участков `кода`.
pub(super) fn readable(line: &str) -> String {
    // второй проход раскрывает ссылку, обёрнутую вокруг картинки
    strip(&strip(line))
}

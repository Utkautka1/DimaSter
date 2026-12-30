//! Markdown для чтения: заголовки, списки, цитаты, код и выделение.

mod html;
mod table;

use super::Paint;

// `код` и **важное** внутри строки; непарные знаки остаются как есть
fn inline(paint: Paint<'_>, text: &str) -> String {
    let mut out = html::readable(text);
    for (mark, style) in [("`", "code"), ("**", "strong")] {
        let parts: Vec<&str> = out.split(mark).collect();
        if parts.len().is_multiple_of(2) {
            continue;
        }
        let painted = parts.iter().enumerate().map(|(i, part)| match i % 2 {
            0 => (*part).to_owned(),
            _ => paint.apply(style, part),
        });
        out = painted.collect();
    }
    out
}

fn block(paint: Paint<'_>, line: &str) -> String {
    let body = line.trim_start();
    let indent = &line[..line.len() - body.len()];
    if body.starts_with('#') {
        return paint.apply("heading", body.trim_start_matches('#').trim_start());
    }
    if let Some(item) = body.strip_prefix("- ").or_else(|| body.strip_prefix("* ")) {
        let bullet = paint.symbol("bullet");
        return format!("{indent}{bullet}{}", inline(paint, item));
    }
    if let Some(quote) = body.strip_prefix('>') {
        let mark = paint.symbol("quote");
        return paint.apply("comment", &format!("{mark}{quote}"));
    }
    inline(paint, line)
}

// строка из одних тегов после очистки исчезает, а не оставляет пустоту
fn prose(paint: Paint<'_>, line: &str, out: &mut Vec<String>) {
    let shown = block(paint, line);
    if line.trim().is_empty() || !shown.trim().is_empty() {
        out.push(shown);
    }
}

pub(super) fn render(paint: Paint<'_>, text: &str) -> Vec<String> {
    let mut fenced = false;
    let mut out = Vec::new();
    let mut rows = Vec::new();
    for line in text.lines().map(super::clean) {
        if !fenced && line.trim_start().starts_with('|') {
            rows.push(line);
            continue;
        }
        out.extend(table::render(paint, &std::mem::take(&mut rows)));
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if fenced {
            out.push(format!("  {}", paint.apply("code", &line)));
        } else {
            prose(paint, &line, &mut out);
        }
    }
    out.extend(table::render(paint, &rows));
    out
}

#[cfg(test)]
mod tests {
    use dimaster_config::Files;

    use super::*;

    #[test]
    fn renders_blocks() {
        let files = Files::default();
        let paint = Paint {
            files: &files,
            colored: false,
        };
        let shown = render(paint, "## T\n- a `b`\n```\n# not heading\n```\n2 ** 3");
        assert_eq!(shown, ["T", "• a b", "  # not heading", "2 ** 3"]);
    }

    #[test]
    fn hides_html_and_aligns_tables() {
        let files = Files::default();
        let paint = Paint {
            files: &files,
            colored: false,
        };
        let source = "<p align=\"center\">\n<a href=\"x\">Docs</a> [Get](u) ![Logo](i.png)\n</p>\n`<p>` Vec<u8> a < b [`help`](h.md)\n| a | `b|c` |\n|---|---|\n| long | 1 |";
        assert_eq!(
            render(paint, source),
            [
                "Docs Get Logo",
                "<p> Vec<u8> a < b help",
                "a    │ b|c",
                "─────┼────",
                "long │ 1"
            ]
        );
    }
}

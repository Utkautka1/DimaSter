//! Markdown для чтения: заголовки, списки, цитаты, код и выделение.

use super::Paint;

// `код` и **важное** внутри строки; непарные знаки остаются как есть
fn inline(paint: Paint<'_>, text: &str) -> String {
    let mut out = text.to_owned();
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

pub(super) fn render(paint: Paint<'_>, text: &str) -> Vec<String> {
    let mut fenced = false;
    let mut out = Vec::new();
    for line in text.lines().map(super::clean) {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        out.push(match fenced {
            true => format!("  {}", paint.apply("code", &line)),
            false => block(paint, &line),
        });
    }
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
}

//! SVG-значки кнопок окна. Рендер рисует только прямоугольники, поэтому путь
//! сначала превращается в маску, а маска — в полоски равной непрозрачности.

use dimaster_config::IconStyle;
use dimaster_render::Rect;
use svgtypes::{SimplePathSegment as Segment, SimplifyingPathParser};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Path, PathBuilder, PathStroker, Stroke, Transform,
};

// сторона квадрата, в котором заданы пути
const VIEW: f32 = 24.0;
// ступени сглаживания: соседние пиксели одной ступени сливаются в полоску
const LEVELS: u8 = 8;
// защита от огромного пути из конфига
const MAX_SEGMENTS: usize = 256;

/// Настройки значка с уже посчитанными размерами в пикселях.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub(crate) style: IconStyle,
    pub(crate) size: u32,
    pub(crate) backdrop: u32,
}

impl Look {
    pub(crate) fn new(style: IconStyle, cell_height: u32) -> Self {
        let or = |value: u32, auto: u32| if value == 0 { auto } else { value };
        let size = or(style.size, cell_height * 4 / 5).max(4);
        let backdrop = or(style.backdrop_size, size * 3 / 2);
        Self {
            style,
            size,
            backdrop,
        }
    }
}

fn add(builder: &mut PathBuilder, segment: Segment) {
    let f = |v: f64| v as f32;
    match segment {
        Segment::MoveTo { x, y } => builder.move_to(f(x), f(y)),
        Segment::LineTo { x, y } => builder.line_to(f(x), f(y)),
        Segment::Quadratic { x1, y1, x, y } => builder.quad_to(f(x1), f(y1), f(x), f(y)),
        Segment::CurveTo {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        } => builder.cubic_to(f(x1), f(y1), f(x2), f(y2), f(x), f(y)),
        Segment::ClosePath => builder.close(),
    }
}

// испорченный путь не рисуется вовсе
fn parse(data: &str) -> Option<Path> {
    let mut builder = PathBuilder::new();
    for segment in SimplifyingPathParser::from(data).take(MAX_SEGMENTS) {
        add(&mut builder, segment.ok()?);
    }
    builder.finish()
}

fn outline(path: Path, style: IconStyle) -> Option<Path> {
    if style.line <= 0.0 {
        return Some(path);
    }
    let (line_cap, line_join) = match style.round {
        true => (LineCap::Round, LineJoin::Round),
        false => (LineCap::Square, LineJoin::Miter),
    };
    let stroke = Stroke {
        width: style.line,
        line_cap,
        line_join,
        ..Stroke::default()
    };
    PathStroker::new().stroke(&path, &stroke, 4.0)
}

fn mask(data: &str, look: Look) -> Option<Mask> {
    let path = outline(parse(data)?, look.style)?;
    let mut mask = Mask::new(look.size, look.size)?;
    let scale = look.size as f32 / VIEW;
    let transform = Transform::from_scale(scale, scale);
    mask.fill_path(&path, FillRule::Winding, true, transform);
    Some(mask)
}

// отрезки строки маски: начало, длина, ступень
fn runs(row: &[u8]) -> Vec<(u32, u32, u8)> {
    let mut found: Vec<(u32, u32, u8)> = Vec::new();
    for (x, &alpha) in row.iter().enumerate() {
        let level = (u16::from(alpha) * u16::from(LEVELS) / 255) as u8;
        match found.last_mut() {
            Some(run) if run.2 == level && run.0 + run.1 == x as u32 => run.1 += 1,
            _ if level > 0 => found.push((x as u32, 1, level)),
            _ => {}
        }
    }
    found
}

fn strip(at: (u32, u32), run: (u32, u32, u8), color: u32) -> Rect {
    Rect {
        x: at.0 + run.0,
        y: at.1,
        width: run.1,
        height: 1,
        color,
        translucent: false,
        radius: 0,
        opacity: f32::from(run.2) / f32::from(LEVELS),
        stroke: None,
    }
}

/// Значок с центром в `center`; пусто, если путь не разобран.
pub(crate) fn rects(data: &str, center: (u32, u32), color: u32, look: Look) -> Vec<Rect> {
    let Some(mask) = mask(data, look) else {
        return Vec::new();
    };
    let corner = |c: u32| c.saturating_sub(look.size / 2);
    let (left, top) = (corner(center.0), corner(center.1));
    let rows = mask.data().chunks(look.size as usize).zip(top..);
    rows.flat_map(|(row, y)| {
        runs(row)
            .into_iter()
            .map(move |r| strip((left, y), r, color))
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use dimaster_config::{parse_with, styles};

    use super::*;

    #[test]
    fn draws_paths_inside_the_square() {
        let look = Look::new(IconStyle::default(), 20);
        let drawn = rects("M6 12H18", (100, 50), 1, look);
        assert!(!drawn.is_empty());
        assert!(drawn.iter().all(|r| r.x >= 92 && r.x + r.width <= 108));
        assert!(rects("nonsense", (100, 50), 1, look).is_empty());
    }

    #[test]
    fn every_built_in_icon_is_visible() {
        let overrides = styles().iter().map(|s| vec![s.literal.to_owned()]);
        for layer in overrides.chain([Vec::new()]) {
            let title = parse_with("return {}", None, &layer)
                .expect("стиль")
                .ui
                .title;
            for button in &title.buttons {
                let path = button.icon.as_deref().expect("значок");
                let look = Look::new(title.icons, 20);
                assert!(!rects(path, (50, 50), 1, look).is_empty(), "{path}");
            }
        }
    }
}

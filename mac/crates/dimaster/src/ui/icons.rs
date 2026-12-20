//! SVG-значки кнопок окна. Рендер рисует только прямоугольники, поэтому
//! путь разбирается и растеризуется собственным кодом без сторонних библиотек,
//! а маска превращается в полоски равной непрозрачности.

use dimaster_config::IconStyle;
use dimaster_render::Rect;

const VIEW: f32 = 24.0;
const LEVELS: u8 = 8;
const MAX_COMMANDS: usize = 256;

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

type Pt = (f32, f32);
type Contour = Vec<Pt>;

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn skip_sep(&mut self) {
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_whitespace() || b == b',' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek_cmd(&mut self) -> Option<u8> {
        self.skip_sep();
        self.bytes
            .get(self.pos)
            .copied()
            .filter(|b| b.is_ascii_alphabetic())
            .inspect(|_| self.pos += 1)
    }

    fn next_num(&mut self) -> Option<f32> {
        self.skip_sep();
        let start = self.pos;
        if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
            self.pos += 1;
        }
        let mut has_digit = false;
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_digit() || b == b'.' {
                has_digit |= b.is_ascii_digit();
                self.pos += 1;
            } else {
                break;
            }
        }
        if !has_digit {
            self.pos = start;
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()?
            .parse::<f32>()
            .ok()
    }

    fn next_flag(&mut self) -> Option<bool> {
        self.skip_sep();
        let b = *self.bytes.get(self.pos)?;
        if b == b'0' || b == b'1' {
            self.pos += 1;
            return Some(b == b'1');
        }
        None
    }
}

fn push_quad(contour: &mut Contour, p0: Pt, p1: Pt, p2: Pt) {
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let u = 1.0 - t;
        let x = u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0;
        let y = u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1;
        contour.push((x, y));
    }
}

fn push_cubic(contour: &mut Contour, p0: Pt, p1: Pt, p2: Pt, p3: Pt) {
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        let u = 1.0 - t;
        let x =
            u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
        let y =
            u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
        contour.push((x, y));
    }
}

struct ArcShape {
    center: Pt,
    radii: Pt,
    rotation: Pt,
    angles: Pt,
}

fn push_arc(
    contour: &mut Contour,
    p0: Pt,
    radii: Pt,
    rotation: f32,
    large: bool,
    sweep: bool,
    p1: Pt,
) {
    if same_point(p0, p1) {
        return;
    }
    let Some(local) = arc_local(p0, p1, radii, rotation) else {
        contour.push(p1);
        return;
    };
    if local.radii.0 < 1e-4 || local.radii.1 < 1e-4 {
        contour.push(p1);
        return;
    }
    let shape = arc_shape(p0, p1, local, large, sweep);
    append_arc_points(contour, shape, sweep);
}

fn same_point(a: Pt, b: Pt) -> bool {
    (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4
}

#[derive(Clone, Copy)]
struct ArcLocal {
    radii: Pt,
    rotation: Pt,
    endpoint: Pt,
}

fn arc_local(p0: Pt, p1: Pt, radii: Pt, rotation: f32) -> Option<ArcLocal> {
    let phi = rotation.to_radians();
    let (sp, cp) = phi.sin_cos();
    let (dx, dy) = ((p0.0 - p1.0) * 0.5, (p0.1 - p1.1) * 0.5);
    let endpoint = (cp * dx + sp * dy, -sp * dx + cp * dy);
    let mut radii = (radii.0.abs(), radii.1.abs());
    if radii.0 < 1e-4 || radii.1 < 1e-4 {
        return Some(ArcLocal {
            radii,
            rotation: (sp, cp),
            endpoint,
        });
    }
    let lambda = endpoint.0.powi(2) / radii.0.powi(2) + endpoint.1.powi(2) / radii.1.powi(2);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        radii = (radii.0 * scale, radii.1 * scale);
    }
    Some(ArcLocal {
        radii,
        rotation: (sp, cp),
        endpoint,
    })
}

fn arc_shape(p0: Pt, p1: Pt, local: ArcLocal, large: bool, sweep: bool) -> ArcShape {
    let (rx, ry) = local.radii;
    let (x1p, y1p) = local.endpoint;
    let num =
        (rx.powi(2) * ry.powi(2) - rx.powi(2) * y1p.powi(2) - ry.powi(2) * x1p.powi(2)).max(0.0);
    let den = (rx.powi(2) * y1p.powi(2) + ry.powi(2) * x1p.powi(2)).max(1e-6);
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let k = sign * (num / den).sqrt();
    let control = (k * rx * y1p / ry, -k * ry * x1p / rx);
    let center = rotate_center(p0, p1, control, local.rotation);
    let angles = arc_angles(local, control, sweep);
    ArcShape {
        center,
        radii: local.radii,
        rotation: local.rotation,
        angles,
    }
}

fn rotate_center(p0: Pt, p1: Pt, control: Pt, rotation: Pt) -> Pt {
    let (sp, cp) = rotation;
    (
        cp * control.0 - sp * control.1 + (p0.0 + p1.0) * 0.5,
        sp * control.0 + cp * control.1 + (p0.1 + p1.1) * 0.5,
    )
}

fn arc_angles(local: ArcLocal, control: Pt, sweep: bool) -> Pt {
    let (rx, ry) = local.radii;
    let (x1p, y1p) = local.endpoint;
    let u = ((x1p - control.0) / rx, (y1p - control.1) / ry);
    let v = ((-x1p - control.0) / rx, (-y1p - control.1) / ry);
    let start = vector_angle((1.0, 0.0), u);
    let mut delta = vector_angle(u, v);
    if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    }
    if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }
    (start, delta)
}

fn vector_angle(u: Pt, v: Pt) -> f32 {
    let dot = u.0 * v.0 + u.1 * v.1;
    let len = ((u.0.powi(2) + u.1.powi(2)) * (v.0.powi(2) + v.1.powi(2)))
        .sqrt()
        .max(1e-6);
    let angle = (dot / len).clamp(-1.0, 1.0).acos();
    if u.0 * v.1 - u.1 * v.0 < 0.0 {
        -angle
    } else {
        angle
    }
}

fn append_arc_points(contour: &mut Contour, shape: ArcShape, _sweep: bool) {
    let (sp, cp) = shape.rotation;
    let (rx, ry) = shape.radii;
    for i in 1..=16 {
        let angle = shape.angles.0 + shape.angles.1 * (i as f32 / 16.0);
        let (sa, ca) = angle.sin_cos();
        contour.push((
            shape.center.0 + cp * rx * ca - sp * ry * sa,
            shape.center.1 + sp * rx * ca + cp * ry * sa,
        ));
    }
}

struct Subpath {
    pts: Contour,
    closed: bool,
}

struct PathParser<'a> {
    parser: Parser<'a>,
    paths: Vec<Subpath>,
    current: Pt,
    start: Pt,
    command: u8,
}

impl PathParser<'_> {
    fn next_command(&mut self) -> Option<bool> {
        if let Some(command) = self.parser.peek_cmd() {
            self.command = command;
            return Some(true);
        }
        self.parser.skip_sep();
        if self.parser.pos >= self.parser.bytes.len() {
            return Some(false);
        }
        if self.command == 0 { None } else { Some(true) }
    }

    fn point(&mut self, relative: bool) -> Option<Pt> {
        let point = (self.parser.next_num()?, self.parser.next_num()?);
        Some(if relative {
            (self.current.0 + point.0, self.current.1 + point.1)
        } else {
            point
        })
    }

    fn step(&mut self) -> Option<()> {
        let relative = self.command.is_ascii_lowercase();
        match self.command.to_ascii_uppercase() {
            b'M' => self.move_to(relative),
            b'L' => self.line_to(relative),
            b'H' => self.horizontal(relative),
            b'V' => self.vertical(relative),
            b'Q' => self.quadratic(relative),
            b'C' => self.cubic(relative),
            b'A' => self.arc(relative),
            b'Z' => {
                self.close();
                Some(())
            }
            _ => None,
        }
    }

    fn move_to(&mut self, relative: bool) -> Option<()> {
        self.current = self.point(relative)?;
        self.start = self.current;
        self.paths.push(Subpath {
            pts: vec![self.current],
            closed: false,
        });
        self.command = if relative { b'l' } else { b'L' };
        Some(())
    }

    fn line_to(&mut self, relative: bool) -> Option<()> {
        self.current = self.point(relative)?;
        self.paths.last_mut()?.pts.push(self.current);
        Some(())
    }

    fn horizontal(&mut self, relative: bool) -> Option<()> {
        let x = self.parser.next_num()?;
        self.current.0 = if relative { self.current.0 + x } else { x };
        self.paths.last_mut()?.pts.push(self.current);
        Some(())
    }

    fn vertical(&mut self, relative: bool) -> Option<()> {
        let y = self.parser.next_num()?;
        self.current.1 = if relative { self.current.1 + y } else { y };
        self.paths.last_mut()?.pts.push(self.current);
        Some(())
    }

    fn quadratic(&mut self, relative: bool) -> Option<()> {
        let control = self.point(relative)?;
        let end = self.point(relative)?;
        push_quad(&mut self.paths.last_mut()?.pts, self.current, control, end);
        self.current = end;
        Some(())
    }

    fn cubic(&mut self, relative: bool) -> Option<()> {
        let first = self.point(relative)?;
        let second = self.point(relative)?;
        let end = self.point(relative)?;
        push_cubic(
            &mut self.paths.last_mut()?.pts,
            self.current,
            first,
            second,
            end,
        );
        self.current = end;
        Some(())
    }

    fn arc(&mut self, relative: bool) -> Option<()> {
        let radii = (self.parser.next_num()?, self.parser.next_num()?);
        let rotation = self.parser.next_num()?;
        let large = self.parser.next_flag()?;
        let sweep = self.parser.next_flag()?;
        let end = self.point(relative)?;
        push_arc(
            &mut self.paths.last_mut()?.pts,
            self.current,
            radii,
            rotation,
            large,
            sweep,
            end,
        );
        self.current = end;
        Some(())
    }

    fn close(&mut self) {
        if let Some(path) = self.paths.last_mut() {
            path.closed = true;
        }
        self.current = self.start;
        self.command = 0;
    }
}

fn parse_path(data: &str) -> Option<Vec<Subpath>> {
    let mut state = PathParser {
        parser: Parser {
            bytes: data.as_bytes(),
            pos: 0,
        },
        paths: Vec::new(),
        current: (0.0, 0.0),
        start: (0.0, 0.0),
        command: 0,
    };
    for _ in 0..MAX_COMMANDS {
        if !state.next_command()? {
            break;
        }
        state.step()?;
    }
    (!state.paths.is_empty()).then_some(state.paths)
}

fn dist_sq_seg(p: Pt, a: Pt, b: Pt) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let len2 = vx * vx + vy * vy;
    if len2 <= 1e-6 {
        return (p.0 - a.0).powi(2) + (p.1 - a.1).powi(2);
    }
    let t = (((p.0 - a.0) * vx + (p.1 - a.1) * vy) / len2).clamp(0.0, 1.0);
    (p.0 - (a.0 + t * vx)).powi(2) + (p.1 - (a.1 + t * vy)).powi(2)
}

fn inside_even_odd(p: Pt, paths: &[Subpath]) -> bool {
    let mut inside = false;
    for sp in paths {
        let n = sp.pts.len();
        if n < 3 {
            continue;
        }
        for i in 0..n {
            let (a, b) = (sp.pts[i], sp.pts[(i + 1) % n]);
            let cross = (a.1 > p.1) != (b.1 > p.1);
            if cross && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
                inside = !inside;
            }
        }
    }
    inside
}

fn hit_stroke(p: Pt, paths: &[Subpath], r2: f32) -> bool {
    for sp in paths {
        for w in sp.pts.windows(2) {
            if dist_sq_seg(p, w[0], w[1]) <= r2 {
                return true;
            }
        }
        if sp.closed && sp.pts.len() >= 2 {
            let (first, last) = (sp.pts[0], *sp.pts.last().unwrap());
            if dist_sq_seg(p, last, first) <= r2 {
                return true;
            }
        }
    }
    false
}

fn rasterize(data: &str, look: Look) -> Option<Vec<u8>> {
    let paths = parse_path(data)?;
    let size = look.size as usize;
    let inv = VIEW / size as f32;
    let r2 = (look.style.line * 0.5).powi(2);
    let stroke = look.style.line > 0.0;
    let mut mask = vec![0u8; size * size];
    for y in 0..size {
        rasterize_row(
            &mut mask[y * size..(y + 1) * size],
            y,
            inv,
            &paths,
            r2,
            stroke,
        );
    }
    Some(mask)
}

fn rasterize_row(row: &mut [u8], y: usize, inv: f32, paths: &[Subpath], r2: f32, stroke: bool) {
    let style = RasterStyle { inv, r2, stroke };
    for (x, alpha) in row.iter_mut().enumerate() {
        let hits = (0..4)
            .flat_map(|sy| (0..4).map(move |sx| (sx, sy)))
            .filter(|&(sx, sy)| sample_hit((x, y), (sx, sy), paths, style))
            .count() as u32;
        *alpha = ((hits * 255 + 8) / 16) as u8;
    }
}

#[derive(Clone, Copy)]
struct RasterStyle {
    inv: f32,
    r2: f32,
    stroke: bool,
}

fn sample_hit(
    pixel: (usize, usize),
    sample: (usize, usize),
    paths: &[Subpath],
    style: RasterStyle,
) -> bool {
    let point = (
        (pixel.0 as f32 + (sample.0 as f32 + 0.5) * 0.25) * style.inv,
        (pixel.1 as f32 + (sample.1 as f32 + 0.5) * 0.25) * style.inv,
    );
    if style.stroke {
        hit_stroke(point, paths, style.r2)
    } else {
        inside_even_odd(point, paths)
    }
}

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
    let Some(mask) = rasterize(data, look) else {
        return Vec::new();
    };
    let corner = |c: u32| c.saturating_sub(look.size / 2);
    let (left, top) = (corner(center.0), corner(center.1));
    let rows = mask.chunks(look.size as usize).zip(top..);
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

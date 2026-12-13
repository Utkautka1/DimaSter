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

fn push_arc(
    contour: &mut Contour,
    p0: Pt,
    r: (f32, f32),
    rot_deg: f32,
    large: bool,
    sweep: bool,
    p1: Pt,
) {
    if (p0.0 - p1.0).abs() < 1e-4 && (p0.1 - p1.1).abs() < 1e-4 {
        return;
    }
    let (mut rx, mut ry) = (r.0.abs(), r.1.abs());
    if rx < 1e-4 || ry < 1e-4 {
        contour.push(p1);
        return;
    }
    let phi = rot_deg.to_radians();
    let (sp, cp) = phi.sin_cos();
    let dx = (p0.0 - p1.0) * 0.5;
    let dy = (p0.1 - p1.1) * 0.5;
    let x1p = cp * dx + sp * dy;
    let y1p = -sp * dx + cp * dy;
    let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = (rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p).max(0.0);
    let den = (rx * rx * y1p * y1p + ry * ry * x1p * x1p).max(1e-6);
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let k = sign * (num / den).sqrt();
    let cxp = k * rx * y1p / ry;
    let cyp = -k * ry * x1p / rx;
    let cx = cp * cxp - sp * cyp + (p0.0 + p1.0) * 0.5;
    let cy = sp * cxp + cp * cyp + (p0.1 + p1.1) * 0.5;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-6);
        let a = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 { -a } else { a }
    };
    let t1 = ang(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dt = ang(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if !sweep && dt > 0.0 {
        dt -= std::f32::consts::TAU;
    } else if sweep && dt < 0.0 {
        dt += std::f32::consts::TAU;
    }
    for i in 1..=16 {
        let a = t1 + dt * (i as f32 / 16.0);
        let (sa, ca) = a.sin_cos();
        contour.push((
            cx + cp * rx * ca - sp * ry * sa,
            cy + sp * rx * ca + cp * ry * sa,
        ));
    }
}

struct Subpath {
    pts: Contour,
    closed: bool,
}

fn parse_path(data: &str) -> Option<Vec<Subpath>> {
    let mut p = Parser {
        bytes: data.as_bytes(),
        pos: 0,
    };
    let mut paths: Vec<Subpath> = Vec::new();
    let mut cur: Pt = (0.0, 0.0);
    let mut start: Pt = (0.0, 0.0);
    let mut cmd = 0u8;
    for _ in 0..MAX_COMMANDS {
        if let Some(c) = p.peek_cmd() {
            cmd = c;
        } else {
            p.skip_sep();
            if p.pos >= p.bytes.len() {
                break;
            }
            if cmd == 0 {
                return None;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let abs_pt = |dx: f32, dy: f32, base: Pt| {
            if rel {
                (base.0 + dx, base.1 + dy)
            } else {
                (dx, dy)
            }
        };
        match cmd.to_ascii_uppercase() {
            b'M' => {
                cur = abs_pt(p.next_num()?, p.next_num()?, cur);
                start = cur;
                paths.push(Subpath {
                    pts: vec![cur],
                    closed: false,
                });
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                cur = abs_pt(p.next_num()?, p.next_num()?, cur);
                paths.last_mut()?.pts.push(cur);
            }
            b'H' => {
                let x = p.next_num()?;
                cur.0 = if rel { cur.0 + x } else { x };
                paths.last_mut()?.pts.push(cur);
            }
            b'V' => {
                let y = p.next_num()?;
                cur.1 = if rel { cur.1 + y } else { y };
                paths.last_mut()?.pts.push(cur);
            }
            b'Q' => {
                let p1 = abs_pt(p.next_num()?, p.next_num()?, cur);
                let p2 = abs_pt(p.next_num()?, p.next_num()?, cur);
                push_quad(&mut paths.last_mut()?.pts, cur, p1, p2);
                cur = p2;
            }
            b'C' => {
                let p1 = abs_pt(p.next_num()?, p.next_num()?, cur);
                let p2 = abs_pt(p.next_num()?, p.next_num()?, cur);
                let p3 = abs_pt(p.next_num()?, p.next_num()?, cur);
                push_cubic(&mut paths.last_mut()?.pts, cur, p1, p2, p3);
                cur = p3;
            }
            b'A' => {
                let (rx, ry) = (p.next_num()?, p.next_num()?);
                let rot = p.next_num()?;
                let large = p.next_flag()?;
                let sweep = p.next_flag()?;
                let p2 = abs_pt(p.next_num()?, p.next_num()?, cur);
                push_arc(
                    &mut paths.last_mut()?.pts,
                    cur,
                    (rx, ry),
                    rot,
                    large,
                    sweep,
                    p2,
                );
                cur = p2;
            }
            b'Z' => {
                if let Some(last) = paths.last_mut() {
                    last.closed = true;
                }
                cur = start;
                cmd = 0;
            }
            _ => return None,
        }
    }
    (!paths.is_empty()).then_some(paths)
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
        for x in 0..size {
            let mut hits = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let pt = (
                        (x as f32 + (sx as f32 + 0.5) * 0.25) * inv,
                        (y as f32 + (sy as f32 + 0.5) * 0.25) * inv,
                    );
                    let hit = if stroke {
                        hit_stroke(pt, &paths, r2)
                    } else {
                        inside_even_odd(pt, &paths)
                    };
                    hits += u32::from(hit);
                }
            }
            mask[y * size + x] = ((hits * 255 + 8) / 16) as u8;
        }
    }
    Some(mask)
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

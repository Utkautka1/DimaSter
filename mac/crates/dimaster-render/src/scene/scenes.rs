//! Сцены кадра: проверяют геометрию и цвета сборщика без видеокарты.
//!
//! Видеокарта в CI недоступна, а ошибки раскладки (сдвиг ячеек, неверный цвет
//! инверсии, поплывшие широкие знаки) видны уже в списке прямоугольников,
//! который сборщик отдаёт шейдеру.

use dimaster_font::FontSystem;
use dimaster_grid::{Point, Selection, SelectionKind, Size, Terminal};

use crate::scene::appearance::Appearance;
use crate::scene::frame::{Builder, Quad, Viewport};
use crate::scene::images::Images;
use crate::text::atlas::Atlas;

const ROWS: u16 = 3;
const COLS: u16 = 10;

/// Кадр после сборки и метрики ячейки, по которым читаются координаты.
struct Scene {
    quads: Vec<Quad>,
    cell: (u32, u32),
    look: Appearance,
}

fn scene_with(input: &str, view: impl FnOnce(&Terminal) -> Viewport<'static>) -> Scene {
    let mut fonts = FontSystem::new(16.0).expect("в системе есть шрифт");
    let m = fonts.metrics();
    let (mut atlas, mut quads) = (Atlas::default(), Vec::new());
    let mut term = Terminal::new(Size {
        rows: ROWS.into(),
        cols: COLS.into(),
    });
    term.advance(input.as_bytes());
    let (view, look) = (view(&term), Appearance::default());
    Builder {
        fonts: &mut fonts,
        atlas: &mut atlas,
        quads: &mut quads,
        look: &look,
        pictures: &mut Images::default(),
    }
    .build(&term, view);
    Scene {
        quads,
        cell: (m.cell_width, m.cell_height),
        look,
    }
}

fn scene(input: &str) -> Scene {
    scene_with(input, |_| Viewport::default())
}

impl Scene {
    /// Номер ячейки по пикселям: (строка, колонка).
    fn cell_of(&self, q: &Quad) -> (u32, u32) {
        let (px, py) = (q.position[0] as u32, q.position[1] as u32);
        let col = (px - self.look.padding.0) / self.cell.0;
        let row = (py - self.look.padding.1 - self.look.top) / self.cell.1;
        (row, col)
    }

    fn solid(&self) -> impl Iterator<Item = &Quad> {
        self.quads.iter().filter(|q| q.uv[0] < 0.0)
    }

    fn painted(&self, color: u32) -> Vec<&Quad> {
        self.solid()
            .filter(|q| q.color & 0xff_ffff == color)
            .collect()
    }
}

const NO_CURSOR: &str = "\x1b[?25l";

#[test]
fn quad_layout_matches_the_shader() {
    // шейдер читает вершины с этим шагом: изменение размера ломает кадр
    assert_eq!(std::mem::size_of::<Quad>(), 36);
}

#[test]
fn same_input_gives_identical_frame() {
    let a = scene("\x1b[31mпривет\x1b[0m world\r\n\x1b[7mрядок\x1b[0m");
    let b = scene("\x1b[31mпривет\x1b[0m world\r\n\x1b[7mрядок\x1b[0m");
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&a.quads),
        bytemuck::cast_slice::<_, u8>(&b.quads)
    );
}

#[test]
fn background_covers_exactly_the_painted_cells() {
    let s = scene(&format!("{NO_CURSOR}\x1b[44mabc"));
    let blue = s.look.ansi[4];
    let cells: Vec<_> = s.painted(blue).iter().map(|q| s.cell_of(q)).collect();
    assert_eq!(cells, [(0, 0), (0, 1), (0, 2)]);
}

#[test]
fn glyphs_advance_by_one_cell() {
    let s = scene(&format!("{NO_CURSOR}ab"));
    let glyphs: Vec<_> = s.quads.iter().filter(|q| q.uv[0] >= 0.0).collect();
    assert_eq!(glyphs.len(), 2);
    let step = glyphs[1].position[0] - glyphs[0].position[0];
    assert!((step - s.cell.0 as f32).abs() < 1.0, "шаг {step}");
}

#[test]
fn wide_character_fills_two_cells() {
    let s = scene(&format!("{NO_CURSOR}\x1b[42m世"));
    let green = s.look.ansi[2];
    let width: f32 = s.painted(green).iter().map(|q| q.size[0]).sum();
    assert!(
        (width - 2.0 * s.cell.0 as f32).abs() < 1.0,
        "ширина {width}"
    );
}

#[test]
fn inverse_swaps_foreground_and_background() {
    let s = scene(&format!("{NO_CURSOR}\x1b[7ma"));
    assert_eq!(s.painted(s.look.foreground).len(), 1);
}

#[test]
fn ansi_color_comes_from_the_palette() {
    let s = scene(&format!("{NO_CURSOR}\x1b[31ma"));
    let glyph = s.quads.iter().find(|q| q.uv[0] >= 0.0).unwrap();
    assert_eq!(glyph.color & 0xff_ffff, s.look.ansi[1]);
}

#[test]
fn truecolor_is_used_as_is() {
    let s = scene(&format!("{NO_CURSOR}\x1b[48;2;1;2;3m "));
    assert_eq!(s.painted(0x010203).len(), 1);
}

#[test]
fn second_row_sits_one_cell_lower() {
    let s = scene(&format!("{NO_CURSOR}\x1b[41ma\r\n\x1b[41mb"));
    let rows: Vec<_> = s
        .painted(s.look.ansi[1])
        .iter()
        .map(|q| q.position[1])
        .collect();
    assert_eq!(rows.len(), 2);
    assert!((rows[1] - rows[0] - s.cell.1 as f32).abs() < 1.0);
}

#[test]
fn offset_moves_the_whole_frame() {
    let still = scene(&format!("{NO_CURSOR}\x1b[41ma"));
    let moved = scene_with(&format!("{NO_CURSOR}\x1b[41ma"), |_| Viewport {
        offset: 4.0,
        ..Viewport::default()
    });
    let red = still.look.ansi[1];
    let (a, b) = (still.painted(red)[0], moved.painted(red)[0]);
    assert!((b.position[1] - a.position[1] - 4.0).abs() < 0.01);
}

#[test]
fn highlight_colors_the_matched_cells_only() {
    let marker = 0x123456;
    let s = scene_with(&format!("{NO_CURSOR}abcd"), |term| {
        let at = |col| Point { line: 0, col };
        let span = term.span(Selection {
            kind: SelectionKind::Simple,
            anchor: at(1),
            head: at(2),
        });
        Viewport {
            highlights: Box::leak(Box::new([(span, marker)])),
            ..Viewport::default()
        }
    });
    let cells: Vec<_> = s.painted(marker).iter().map(|q| s.cell_of(q)).collect();
    assert_eq!(cells, [(0, 1), (0, 2)]);
}

#[test]
fn hidden_cursor_flag_removes_it() {
    let shown = scene("");
    let hidden = scene_with("", |_| Viewport {
        cursor_hidden: true,
        ..Viewport::default()
    });
    assert_eq!(shown.painted(shown.look.cursor).len(), 1);
    assert!(hidden.painted(hidden.look.cursor).is_empty());
}

#[test]
fn cursor_follows_the_text() {
    let s = scene("abc");
    let cursor = s.painted(s.look.cursor);
    assert_eq!(s.cell_of(cursor[0]).1, 3);
}

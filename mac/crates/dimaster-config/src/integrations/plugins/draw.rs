//! Свободное рисование: `draw.lua` возвращает список фигур поверх окна.
//!
//! Круги и графики собираются из этих примитивов на самом Lua (prelude), так
//! что Rust знает только прямоугольник, линию, многоугольник и текст.

use mlua::{Function, Table, Value};

use super::{Plugins, Snapshot};
use crate::parse_color;

// пиксели в обе стороны: отрицательные отсчитываются от правого или нижнего края
const LIMIT: f32 = 20_000.0;

/// Цвет и непрозрачность фигуры.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paint {
    /// `None` — цвет текста темы.
    pub color: Option<u32>,
    /// Непрозрачность фигуры (0.0..=1.0).
    pub opacity: f32,
}

/// Графический примитив, рисуемый поверх окна из `draw.lua`.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Прямоугольник со скруглёнными углами.
    Rect {
        /// Координаты левого верхнего угла `(x, y)`.
        at: (f32, f32),
        /// Ширина и высота в пикселях.
        size: (f32, f32),
        /// Радиус скругления углов в пикселях.
        radius: u32,
        /// Цвет и непрозрачность заливки.
        paint: Paint,
        /// Необязательное действие при клике.
        click: Option<String>,
    },
    /// Отрезок между двумя точками.
    Line {
        /// Начальная точка `(x1, y1)`.
        from: (f32, f32),
        /// Конечная точка `(x2, y2)`.
        to: (f32, f32),
        /// Толщина линии в пикселях.
        width: f32,
        /// Цвет и непрозрачность линии.
        paint: Paint,
        /// Необязательное действие при клике.
        click: Option<String>,
    },
    /// Замкнутый многоугольник по списку вершин.
    Polygon {
        /// Список координат вершин `(x, y)`.
        points: Vec<(f32, f32)>,
        /// Цвет и непрозрачность заливки.
        paint: Paint,
        /// Необязательное действие при клике.
        click: Option<String>,
    },
    /// Текстовая надпись.
    Text {
        /// Координаты точки привязки `(x, y)`.
        at: (f32, f32),
        /// Отображаемая строка.
        text: String,
        /// Цвет и непрозрачность текста.
        paint: Paint,
        /// Необязательное действие при клике.
        click: Option<String>,
    },
}

impl Shape {
    /// Действие или Lua-callback при клике по фигуре.
    pub fn click(&self) -> Option<&str> {
        match self {
            Self::Rect { click, .. }
            | Self::Line { click, .. }
            | Self::Polygon { click, .. }
            | Self::Text { click, .. } => click.as_deref(),
        }
    }
}

fn number(table: &Table, key: &str, default: f32) -> f32 {
    let value = table.get::<Option<f32>>(key).ok().flatten();
    let value = value.filter(|v| v.is_finite()).unwrap_or(default);
    value.clamp(-LIMIT, LIMIT)
}

fn pair(table: &Table, x: &str, y: &str) -> (f32, f32) {
    (number(table, x, 0.0), number(table, y, 0.0))
}

fn paint(table: &Table) -> Paint {
    let color: Option<String> = table.get("color").ok().flatten();
    Paint {
        color: color.as_deref().and_then(parse_color),
        opacity: number(table, "opacity", 1.0)
            .max(dimaster_limits::opacity_range().0)
            .min(dimaster_limits::opacity_range().1),
    }
}

// плоский список `{ x1, y1, x2, y2, ... }`
fn points(table: &Table) -> Vec<(f32, f32)> {
    let list: Vec<f32> = table.get("points").unwrap_or_default();
    let pairs = list
        .as_chunks::<2>()
        .0
        .iter()
        .take(dimaster_limits::PLUGIN_POINTS.size());
    pairs
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .map(|p| (p[0].clamp(-LIMIT, LIMIT), p[1].clamp(-LIMIT, LIMIT)))
        .collect()
}

fn line(table: &Table, paint: Paint, click: Option<String>) -> Shape {
    Shape::Line {
        from: pair(table, "x1", "y1"),
        to: pair(table, "x2", "y2"),
        width: number(table, "width", 1.0).clamp(1.0, 200.0),
        paint,
        click,
    }
}

fn rect_shape(table: &Table, paint: Paint, click: Option<String>) -> Shape {
    Shape::Rect {
        at: pair(table, "x", "y"),
        size: pair(table, "width", "height"),
        radius: number(table, "radius", 0.0).max(0.0) as u32,
        paint,
        click,
    }
}

fn shape(table: &Table) -> Option<Shape> {
    let kind: String = table.get("kind").ok()?;
    let paint = paint(table);
    let click = table
        .get::<Option<String>>("click")
        .ok()
        .flatten()
        .filter(|s| !s.is_empty());
    Some(match kind.as_str() {
        "rect" => rect_shape(table, paint, click),
        "line" => line(table, paint, click),
        "polygon" => Shape::Polygon {
            points: points(table),
            paint,
            click,
        },
        "text" => Shape::Text {
            at: pair(table, "x", "y"),
            text: table.get("text").ok()?,
            paint,
            click,
        },
        _ => return None,
    })
}

// вложенные списки (круг, график) разворачиваются по порядку
fn collect(table: &Table, depth: u8, out: &mut Vec<Shape>) {
    if table.contains_key("kind").unwrap_or(false) {
        out.extend(shape(table));
        return;
    }
    for value in table.sequence_values::<Value>().flatten() {
        if out.len() >= dimaster_limits::PLUGIN_SHAPES.size() {
            break;
        }
        if let Value::Table(inner) = value
            && depth < 4
        {
            collect(&inner, depth + 1, out);
        }
    }
}

impl Plugins {
    /// Фигуры из `draw.lua`; пусто, если рисовать нечего или функция упала.
    pub fn draw(&self, facts: &[(String, String)], snapshot: Snapshot) -> Vec<Shape> {
        self.prepare_call(snapshot);
        let result = self.info(facts).and_then(|info| {
            let render: Function = self.registry.get("draw")?;
            render.call::<Option<Table>>(info)
        });
        let mut shapes = Vec::new();
        match result {
            Ok(Some(table)) => collect(&table, 0, &mut shapes),
            Ok(None) => {}
            Err(e) => log::warn!("draw.lua: {e}"),
        }
        shapes.truncate(dimaster_limits::PLUGIN_SHAPES.size());
        shapes
    }
}

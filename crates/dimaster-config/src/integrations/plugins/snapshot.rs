//! Снимок состояния терминала, который Lua видит во время вызова плагина.
//!
//! Плагин никогда не держит прямую ссылку на сетку: снимок передаётся по значению
//! на один вызов, поэтому потоки вывода и окна не блокируют друг друга.

/// Положение и внешний вид курсора в сетке терминала.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CursorInfo {
    pub row: usize,
    pub col: usize,
    pub visible: bool,
    pub shape: String,
}

/// Размеры терминала в ячейках и окна в пикселях.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GridSize {
    pub rows: usize,
    pub cols: usize,
    pub width: u32,
    pub height: u32,
    pub cell_width: u32,
    pub cell_height: u32,
}

/// Основные цвета текущей темы в формате `#rrggbb`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ThemeSnapshot {
    pub name: String,
    pub foreground: String,
    pub background: String,
    pub cursor: String,
    pub selection_bg: String,
    pub skin: String,
    pub style: String,
}

/// Одна видимая ячейка сетки для чтения из Lua (`dimaster.cell`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CellSnapshot {
    pub ch: String,
    pub fg: Option<String>,
    pub bg: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub dim: bool,
    pub reverse: bool,
    pub wide: bool,
}

/// Видимая строка сетки (`dimaster.row`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RowSnapshot {
    pub text: String,
    pub wrapped: bool,
    pub cells: Vec<CellSnapshot>,
}

/// Что плагин может узнать о терминале в момент вызова.
#[derive(Debug, Default, Clone)]
pub struct Snapshot {
    pub title: String,
    pub cwd: String,
    pub selection: String,
    pub screen: String,
    /// Последние строки истории вместе с экраном; пусто для бара и рисования.
    pub history: String,
    pub mode: String,
    pub alternate: bool,
    pub focused: bool,
    pub scroll: usize,
    pub line: String,
    pub clipboard: String,
    pub cursor: CursorInfo,
    pub size: GridSize,
    pub theme: ThemeSnapshot,
    pub env: Vec<(String, String)>,
    /// Видимые строки сетки; заполняется там, где плагин может читать ячейки.
    pub rows: Vec<RowSnapshot>,
}

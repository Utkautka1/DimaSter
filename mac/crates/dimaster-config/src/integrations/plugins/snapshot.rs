//! Снимок состояния терминала, который Lua видит во время вызова плагина.
//!
//! Плагин никогда не держит прямую ссылку на сетку: снимок передаётся по значению
//! на один вызов, поэтому потоки вывода и окна не блокируют друг друга.

/// Положение и внешний вид курсора в сетке терминала.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CursorInfo {
    /// Строка курсора (0-based).
    pub row: usize,
    /// Столбец курсора (0-based).
    pub col: usize,
    /// Видим ли курсор.
    pub visible: bool,
    /// Форма курсора (`block`, `bar`, `underline`).
    pub shape: String,
}

/// Размеры терминала в ячейках и окна в пикселях.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GridSize {
    /// Количество строк сетки.
    pub rows: usize,
    /// Количество столбцов сетки.
    pub cols: usize,
    /// Ширина окна в пикселях.
    pub width: u32,
    /// Высота окна в пикселях.
    pub height: u32,
    /// Ширина одной ячейки в пикселях.
    pub cell_width: u32,
    /// Высота одной ячейки в пикселях.
    pub cell_height: u32,
}

/// Основные цвета текущей темы в формате `#rrggbb`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ThemeSnapshot {
    /// Имя активной темы.
    pub name: String,
    /// Основной цвет текста.
    pub foreground: String,
    /// Основной цвет фона.
    pub background: String,
    /// Цвет курсора.
    pub cursor: String,
    /// Цвет фона выделения.
    pub selection_bg: String,
    /// Имя активного скина витрины.
    pub skin: String,
    /// Имя активного стиля витрины.
    pub style: String,
}

/// Одна видимая ячейка сетки для чтения из Lua (`dimaster.cell`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CellSnapshot {
    /// Символ ячейки.
    pub ch: String,
    /// Цвет текста в формате `#rrggbb`.
    pub fg: Option<String>,
    /// Цвет фона в формате `#rrggbb`.
    pub bg: Option<String>,
    /// Признак жирного начертания.
    pub bold: bool,
    /// Признак курсива.
    pub italic: bool,
    /// Признак подчёркивания.
    pub underline: bool,
    /// Признак тусклого начертания.
    pub dim: bool,
    /// Признак инверсии цветов.
    pub reverse: bool,
    /// Является ли ячейка широким символом (2 колонки).
    pub wide: bool,
}

/// Видимая строка сетки (`dimaster.row`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RowSnapshot {
    /// Текст строки.
    pub text: String,
    /// Перенесена ли строка со следующей/предыдущей.
    pub wrapped: bool,
    /// Ячейки строки с атрибутами.
    pub cells: Vec<CellSnapshot>,
}

/// Что плагин может узнать о терминале в момент вызова.
#[derive(Debug, Default, Clone)]
pub struct Snapshot {
    /// Текущий заголовок окна.
    pub title: String,
    /// Текущий рабочий каталог.
    pub cwd: String,
    /// Выделенный пользователем текст.
    pub selection: String,
    /// Текст видимого экрана терминала.
    pub screen: String,
    /// Последние строки истории вместе с экраном; пусто для бара и рисования.
    pub history: String,
    /// Текущий режим терминала.
    pub mode: String,
    /// Активен ли альтернативный буфер экрана.
    pub alternate: bool,
    /// Находится ли окно в фокусе ввода.
    pub focused: bool,
    /// Текущее смещение прокрутки от низа в строках.
    pub scroll: usize,
    /// Строка под курсором.
    pub line: String,
    /// Содержимое буфера обмена.
    pub clipboard: String,
    /// Положение и форма курсора.
    pub cursor: CursorInfo,
    /// Размеры сетки и окна.
    pub size: GridSize,
    /// Снимок цветов и имени активной темы.
    pub theme: ThemeSnapshot,
    /// Выбранные переменные окружения `(имя, значение)`.
    pub env: Vec<(String, String)>,
    /// Видимые строки сетки; заполняется там, где плагин может читать ячейки.
    pub rows: Vec<RowSnapshot>,
}

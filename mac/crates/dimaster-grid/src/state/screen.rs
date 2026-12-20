//! Буфер видимых строк с областью прокрутки и историей.

use std::collections::VecDeque;

use crate::history::row_heap_bytes;
use crate::{Cell, Row, Size};

/// Экран (основной или альтернативный).
#[derive(Debug)]
pub struct Screen {
    pub(crate) rows: Vec<Row>,
    /// Строки, ушедшие вверх (O(1) кольцевой буфер без синхронного сжатия на `\n`).
    pub(crate) history: VecDeque<Row>,
    // сколько строк уже вытеснено из истории: делает номера строк постоянными
    pub(crate) evicted: u64,
    // максимум строк истории; 0 отключает её
    pub(crate) limit: usize,
    // false — картинки не переживают уход строки в историю
    pub(crate) keep_images: bool,
    // false — строки без автопереноса при смене ширины переносятся как все
    pub(crate) clip_unwrapped: bool,
    // область прокрутки, обе границы включительно
    pub(crate) top: usize,
    pub(crate) bottom: usize,
    // боковые поля, включительно
    pub(crate) left: usize,
    pub(crate) right: usize,
}

impl Screen {
    pub(crate) fn new(size: Size, limit: usize) -> Self {
        let rows = vec![Row::new(size.cols, &Cell::default()); size.rows];
        let history = VecDeque::new();
        Self {
            rows,
            history,
            evicted: 0,
            limit,
            keep_images: true,
            clip_unwrapped: true,
            top: 0,
            bottom: size.rows - 1,
            left: 0,
            right: size.cols - 1,
        }
    }

    /// Возвращает срез видимых строк экрана.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Количество строк в сжатой истории за O(1).
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// Строки истории с возвратом копии для внешнего API.
    pub fn history(&self) -> impl DoubleEndedIterator<Item = Row> + '_ {
        self.history.iter().cloned()
    }

    /// Оценочный объём памяти, занятый историей (в байтах).
    pub fn history_bytes(&self) -> usize {
        self.history.iter().map(row_heap_bytes).sum()
    }

    pub(crate) fn cols(&self) -> usize {
        self.rows[0].cells.len()
    }

    /// Прокручивает область вверх; в историю уходят только строки с самого верха.
    ///
    /// Буфер вытесненной строки переиспользуется как новая пустая: при заполненной
    /// истории прокрутка идёт за O(1) по памяти и без синхронного сжатия в UTF-8.
    pub(crate) fn scroll_up(&mut self, count: usize, fill: &Cell) {
        if self.narrowed() {
            return self.scroll_span(count, true, fill);
        }
        let count = count.min(self.bottom - self.top + 1);
        let cols = self.cols();
        for _ in 0..count {
            self.rows[self.top..=self.bottom].rotate_left(1);
            let mut row = std::mem::replace(&mut self.rows[self.bottom], Row::empty());
            let mut recycled = None;
            if self.top == 0 && self.limit > 0 {
                if self.history.len() >= self.limit {
                    self.evicted += 1;
                    recycled = self.history.pop_front();
                }
                if !self.keep_images {
                    row.images.clear();
                }
                self.history.push_back(row);
                row = recycled.unwrap_or_else(Row::empty);
            }
            row.reset(cols, fill);
            self.rows[self.bottom] = row;
        }
    }

    pub(crate) fn scroll_down(&mut self, count: usize, fill: &Cell) {
        if self.narrowed() {
            return self.scroll_span(count, false, fill);
        }
        let count = count.min(self.bottom - self.top + 1);
        let blank = Row::new(self.cols(), fill);
        for _ in 0..count {
            self.rows.remove(self.bottom);
            self.rows.insert(self.top, blank.clone());
        }
    }

    // В истории храним готовый Row в кольцевом буфере — O(1) без сжатия на каждый `\n`
    pub(crate) fn remember(&mut self, row: &mut Row) {
        if self.limit == 0 {
            return;
        }
        if self.history.len() >= self.limit {
            self.evicted += 1;
            self.history.pop_front();
        }
        let mut stored = std::mem::replace(row, Row::empty());
        if !self.keep_images {
            stored.images.clear();
        }
        self.history.push_back(stored);
    }

    pub(crate) fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        let excess = self.history.len().saturating_sub(limit);
        self.history.drain(..excess);
        self.evicted += excess as u64;
    }

    /// Меняет размер без переразбиения: так ведёт себя альтернативный экран,
    /// который программа всё равно перерисует сама.
    pub(crate) fn resize(&mut self, size: Size) {
        self.rows
            .resize(size.rows, Row::new(size.cols, &Cell::default()));
        self.rows.iter_mut().for_each(|r| {
            r.resize(size.cols);
            r.images.retain(|p| p.col < size.cols);
        });
        self.top = 0;
        self.bottom = size.rows - 1;
        self.reset_margins();
    }
}

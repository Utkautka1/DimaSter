//! Состояние TUI-экранов `Search`, `Inspect` (`Runs`/`Session`/`Stats`) и `Output`.

use crate::config::{FilterMode, HistoryConfig, SearchMode};
use crate::store::{HistoryEntry, HistoryStats, QueryScope, Store};

/// Активный экран TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// Главный экран поиска с фильтрами.
    Search,
    /// Экран подробного разбора выбранной команды (`Ctrl+O`).
    Inspect,
    /// Экран просмотра сохранённого вывода команды.
    Output,
}

/// Активная вкладка экрана `Inspect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectTab {
    /// Все запуски выбранной команды.
    Runs,
    /// Все команды текущей сессии.
    Session,
    /// Общая статистика и топ команд.
    Stats,
}

/// Итоговое действие, которое TUI возвращает вызывающей оболочке.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// Пользователь вышел без выбора.
    Cancel,
    /// Вставить команду в строку ввода без запуска (`Tab`).
    Edit(String),
    /// Вставить и сразу выполнить команду (`Enter`).
    Run(String),
}

/// Мутабельное состояние интерактивного интерфейса истории.
pub struct App<'a> {
    /// Конфигурация цветов и поведения.
    pub cfg: &'a HistoryConfig,
    /// Ссылка на SQLite-хранилище.
    pub store: &'a Store,
    /// Текущий хост (`user@host`).
    pub hostname: String,
    /// Текущая сессия оболочки.
    pub session: String,
    /// Текущий каталог.
    pub cwd: String,
    /// Активный экран.
    pub screen: Screen,
    /// Активная вкладка `Inspect`.
    pub tab: InspectTab,
    /// Активная область фильтрации (`Ctrl+R`).
    pub filter: FilterMode,
    /// Режим сопоставления запроса (`Ctrl+S`).
    pub search_mode: SearchMode,
    /// Текст поисковой строки.
    pub query: String,
    /// Позиция курсора внутри `query` (в символах).
    pub cursor: usize,
    /// Короткое сообщение в строке статуса (например, `Copied!`).
    pub notice: Option<String>,
    /// Общее число записей в базе.
    pub total_count: i64,
    /// Найденные записи на экране `Search`.
    pub entries: Vec<HistoryEntry>,
    /// Выбранный индекс в `entries`.
    pub selected: usize,
    /// Записи текущей вкладки `Inspect`.
    pub inspect_entries: Vec<HistoryEntry>,
    /// Выбранный индекс в `inspect_entries`.
    pub inspect_selected: usize,
    /// Сводная статистика для вкладки `Stats`.
    pub stats: HistoryStats,
    /// Строки вывода для экрана `Output`.
    pub output_lines: Vec<String>,
    /// Смещение прокрутки экрана `Output`.
    pub output_scroll: usize,
    /// Результат для завершения цикла событий.
    pub outcome: Option<Selection>,
}

impl<'a> App<'a> {
    /// Создаёт состояние и сразу загружает первую выборку записей.
    pub fn new(
        cfg: &'a HistoryConfig,
        store: &'a Store,
        hostname: String,
        session: String,
        cwd: String,
        initial_query: String,
    ) -> Self {
        let mut app = Self::blank(cfg, store, hostname, session, cwd, initial_query);
        app.refresh_search();
        app
    }

    fn blank(
        cfg: &'a HistoryConfig,
        store: &'a Store,
        hostname: String,
        session: String,
        cwd: String,
        query: String,
    ) -> Self {
        let (cursor, filter) = (query.chars().count(), cfg.filter_mode);
        let total_count = store.count().unwrap_or(0);
        Self {
            cfg,
            store,
            hostname,
            session,
            cwd,
            screen: Screen::Search,
            tab: InspectTab::Runs,
            filter,
            search_mode: cfg.search_mode,
            query,
            cursor,
            notice: None,
            total_count,
            entries: Vec::new(),
            selected: 0,
            inspect_entries: Vec::new(),
            inspect_selected: 0,
            stats: HistoryStats::default(),
            output_lines: Vec::new(),
            output_scroll: 0,
            outcome: None,
        }
    }

    /// Перечитывает список команд по текущему фильтру и запросу.
    pub fn refresh_search(&mut self) {
        let scope = QueryScope {
            query: &self.query,
            mode: self.filter,
            search_mode: self.search_mode,
            hostname: &self.hostname,
            session: &self.session,
            cwd: &self.cwd,
            limit: self.cfg.max_results,
        };
        self.total_count = self.store.count().unwrap_or(0);
        self.entries = self.store.search(&scope).unwrap_or_default();
        self.selected = self.selected.min(self.entries.len().saturating_sub(1));
    }

    /// Перечитывает данные активной вкладки `Inspect`.
    pub fn refresh_inspect(&mut self) {
        match self.tab {
            InspectTab::Runs => self.load_runs(),
            InspectTab::Session => self.load_session(),
            InspectTab::Stats => {
                self.stats = self
                    .store
                    .stats(self.cfg.stats_top_limit)
                    .unwrap_or_default();
                self.inspect_entries.clear();
            }
        }
        let max = self.inspect_entries.len().saturating_sub(1);
        self.inspect_selected = self.inspect_selected.min(max);
    }

    fn load_runs(&mut self) {
        let cmd = self
            .current_entry()
            .map(|e| e.command.clone())
            .unwrap_or_default();
        self.inspect_entries = self
            .store
            .runs_for(&cmd, self.cfg.max_inspect_rows)
            .unwrap_or_default();
    }

    fn load_session(&mut self) {
        let sess = self
            .current_entry()
            .map(|e| e.session.clone())
            .unwrap_or_else(|| self.session.clone());
        self.inspect_entries = self
            .store
            .session_entries(&sess, self.cfg.max_inspect_rows)
            .unwrap_or_default();
    }

    /// Возвращает выделенную запись на экране `Search`.
    pub fn current_entry(&self) -> Option<&HistoryEntry> {
        self.entries.get(self.selected)
    }

    /// Возвращает выделенную запись на экране `Inspect`.
    pub fn current_inspect(&self) -> Option<&HistoryEntry> {
        self.inspect_entries.get(self.inspect_selected)
    }

    /// Открывает экран `Output` для выбранного запуска в `Inspect`.
    pub fn open_output(&mut self) {
        let text = self
            .current_inspect()
            .and_then(|e| e.output.as_deref())
            .filter(|s| !s.is_empty());
        self.output_lines = match text {
            Some(raw) => raw.lines().map(str::to_owned).collect(),
            None => vec![
                "Output unavailable — nothing was captured for this run.".to_owned(),
                "Tip: pass --output when calling `dimaster history record`.".to_owned(),
            ],
        };
        self.output_scroll = 0;
        self.screen = Screen::Output;
    }

    /// Удаляет выделенную запись в текущем экране.
    pub fn delete_selected(&mut self) {
        let id = match self.screen {
            Screen::Search => self.current_entry().map(|e| e.id),
            Screen::Inspect => self.current_inspect().map(|e| e.id),
            Screen::Output => None,
        };
        if let Some(id) = id
            && self.store.delete(id).unwrap_or(false)
        {
            self.notice = Some(self.cfg.texts.deleted_notice.clone());
            self.refresh_search();
            if self.screen == Screen::Inspect {
                self.refresh_inspect();
            }
        }
    }

    /// Вставляет символ в позицию курсора.
    pub fn insert_char(&mut self, ch: char) {
        let byte_pos = char_to_byte(&self.query, self.cursor);
        self.query.insert(byte_pos, ch);
        self.cursor += 1;
        self.selected = 0;
        self.refresh_search();
    }

    /// Удаляет символ слева от курсора.
    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let end = char_to_byte(&self.query, self.cursor);
        let start = char_to_byte(&self.query, self.cursor - 1);
        self.query.drain(start..end);
        self.cursor -= 1;
        self.selected = 0;
        self.refresh_search();
    }

    /// Удаляет символ под курсором.
    pub fn delete_forward(&mut self) {
        let len = self.query.chars().count();
        if self.cursor >= len {
            return;
        }
        let start = char_to_byte(&self.query, self.cursor);
        let end = char_to_byte(&self.query, self.cursor + 1);
        self.query.drain(start..end);
        self.selected = 0;
        self.refresh_search();
    }

    /// Удаляет слово слева от курсора (`Ctrl+W` / `Alt+Backspace`).
    pub fn delete_prev_word(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let chars: Vec<char> = self.query.chars().collect();
        let mut start = self.cursor;
        while start > 0 && chars[start - 1].is_whitespace() {
            start -= 1;
        }
        while start > 0 && !chars[start - 1].is_whitespace() {
            start -= 1;
        }
        let s = char_to_byte(&self.query, start);
        let e = char_to_byte(&self.query, self.cursor);
        self.query.drain(s..e);
        self.cursor = start;
        self.selected = 0;
        self.refresh_search();
    }

    /// Очищает строку запроса до курсора (`Ctrl+U`).
    pub fn kill_to_start(&mut self) {
        let e = char_to_byte(&self.query, self.cursor);
        self.query.drain(..e);
        self.cursor = 0;
        self.selected = 0;
        self.refresh_search();
    }

    /// Очищает строку запроса после курсора (`Ctrl+K`).
    pub fn kill_to_end(&mut self) {
        let s = char_to_byte(&self.query, self.cursor);
        self.query.truncate(s);
        self.selected = 0;
        self.refresh_search();
    }
}

fn char_to_byte(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map_or(text.len(), |(i, _)| i)
}

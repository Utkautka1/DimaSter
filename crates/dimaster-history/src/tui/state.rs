//! Состояние TUI-экранов `Search`, `Inspect` (`Runs`/`Session`/`Stats`) и `Output`.

use crate::config::{FilterMode, HistoryConfig};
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
    /// Активная область фильтрации.
    pub filter: FilterMode,
    /// Текст поисковой строки.
    pub query: String,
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
        let mut app = Self {
            cfg,
            store,
            hostname,
            session,
            cwd,
            screen: Screen::Search,
            tab: InspectTab::Runs,
            filter: cfg.filter_mode,
            query: initial_query,
            total_count: store.count().unwrap_or(0),
            entries: Vec::new(),
            selected: 0,
            inspect_entries: Vec::new(),
            inspect_selected: 0,
            stats: HistoryStats::default(),
            output_lines: Vec::new(),
            output_scroll: 0,
            outcome: None,
        };
        app.refresh_search();
        app
    }

    /// Перечитывает список команд по текущему фильтру и запросу.
    pub fn refresh_search(&mut self) {
        let scope = QueryScope {
            query: &self.query,
            mode: self.filter,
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
            InspectTab::Runs => {
                let cmd = self
                    .current_entry()
                    .map(|e| e.command.clone())
                    .unwrap_or_default();
                self.inspect_entries = self.store.runs_for(&cmd, 200).unwrap_or_default();
            }
            InspectTab::Session => {
                let sess = self
                    .current_entry()
                    .map(|e| e.session.clone())
                    .unwrap_or_else(|| self.session.clone());
                self.inspect_entries = self.store.session_entries(&sess, 200).unwrap_or_default();
            }
            InspectTab::Stats => {
                self.stats = self.store.stats(20).unwrap_or_default();
                self.inspect_entries.clear();
            }
        }
        self.inspect_selected = self
            .inspect_selected
            .min(self.inspect_entries.len().saturating_sub(1));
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
                "Вывод для этого запуска не сохранён.".to_owned(),
                "Подсказка: сохраняйте вывод через `dimaster history record --output ...`."
                    .to_owned(),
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
            self.refresh_search();
            if self.screen == Screen::Inspect {
                self.refresh_inspect();
            }
        }
    }
}

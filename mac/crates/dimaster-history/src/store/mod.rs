//! SQLite-хранилище истории команд (`~/.local/share/dimaster/history.db`).

pub mod import;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, Row, params};

use crate::config::{FilterMode, SearchMode};

/// Одна сохранённая запись запуска команды.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    /// Внутренний идентификатор записи.
    pub id: i64,
    /// Время запуска (Unix-секунды).
    pub timestamp: i64,
    /// Длительность выполнения (миллисекунды).
    pub duration_ms: i64,
    /// Код возврата (`0` — успех).
    pub exit_code: i32,
    /// Текст команды.
    pub command: String,
    /// Рабочий каталог на момент запуска.
    pub cwd: String,
    /// Идентификатор сессии оболочки.
    pub session: String,
    /// Имя пользователя и хоста (`user@host`).
    pub hostname: String,
    /// Имя оболочки (`zsh`, `bash`, `fish`).
    pub shell: String,
    /// Сохранённый вывод команды (если был передан/захвачен).
    pub output: Option<String>,
}

/// Входные данные для добавления новой записи.
#[derive(Debug, Clone)]
pub struct NewEntry {
    /// Время запуска (Unix-секунды).
    pub timestamp: i64,
    /// Длительность выполнения (миллисекунды).
    pub duration_ms: i64,
    /// Код возврата.
    pub exit_code: i32,
    /// Текст команды.
    pub command: String,
    /// Рабочий каталог.
    pub cwd: String,
    /// Идентификатор сессии.
    pub session: String,
    /// Хост (`user@host`).
    pub hostname: String,
    /// Оболочка.
    pub shell: String,
    /// Необязательный сохранённый вывод команды.
    pub output: Option<String>,
}

/// Контекст фильтрации при поиске.
#[derive(Debug, Clone, Default)]
pub struct QueryScope<'a> {
    /// Подстрока поиска (без учёта регистра).
    pub query: &'a str,
    /// Режим фильтрации (`GLOBAL`, `HOST`, `SESSION`, `DIRECTORY`).
    pub mode: FilterMode,
    /// Режим сопоставления (`FULL`, `PREFIX`, `FUZZY`).
    pub search_mode: SearchMode,
    /// Текущий хост для фильтра `Host`.
    pub hostname: &'a str,
    /// Текущая сессия для фильтра `Session`.
    pub session: &'a str,
    /// Текущий каталог для фильтра `Directory`.
    pub cwd: &'a str,
    /// Максимум возвращаемых записей.
    pub limit: usize,
}

/// Сводная статистика по истории для вкладки `Stats`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HistoryStats {
    /// Общее число записей.
    pub total: i64,
    /// Число уникальных команд.
    pub unique_commands: i64,
    /// Число успешных запусков (`exit_code == 0`).
    pub succeeded: i64,
    /// Топ самых частых команд `(command, count)`.
    pub top_commands: Vec<(String, i64)>,
}

/// Обёртка над подключением SQLite с методами записи, поиска и статистики.
pub struct Store {
    conn: Connection,
}

/// Стандартный путь к базе истории (`$XDG_DATA_HOME/dimaster/history.db`).
pub fn default_db_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(base.join("dimaster/history.db"))
}

impl Store {
    /// Открывает (или создаёт) файл SQLite-базы и применяет схему.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        init_schema(&conn)?;
        Ok(Self { conn })
    }

    /// Открывает временную in-memory базу (для тестов).
    pub fn open_memory() -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        init_schema(&conn)?;
        Ok(Self { conn })
    }

    /// Добавляет запись (дубликат по `(timestamp, cwd, command)` игнорируется).
    pub fn record(&self, entry: &NewEntry) -> rusqlite::Result<bool> {
        let cmd = entry.command.trim();
        if cmd.is_empty() {
            return Ok(false);
        }
        let changed = self.conn.execute(
            "INSERT OR IGNORE INTO history
             (timestamp, duration_ms, exit_code, command, cwd, session, hostname, shell, output)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                entry.timestamp,
                entry.duration_ms.max(0),
                entry.exit_code,
                cmd,
                entry.cwd,
                entry.session,
                entry.hostname,
                entry.shell,
                entry.output,
            ],
        )?;
        Ok(changed > 0)
    }

    /// Удаляет запись по идентификатору.
    pub fn delete(&self, id: i64) -> rusqlite::Result<bool> {
        let changed = self
            .conn
            .execute("DELETE FROM history WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }

    /// Общее количество записей в базе.
    pub fn count(&self) -> rusqlite::Result<i64> {
        self.conn
            .query_row("SELECT COUNT(*) FROM history", [], |r| r.get(0))
    }

    /// Ищет записи по подстроке и области фильтрации (сначала самые свежие).
    pub fn search(&self, scope: &QueryScope<'_>) -> rusqlite::Result<Vec<HistoryEntry>> {
        let like = build_like(scope.query.trim(), scope.search_mode);
        let limit = scope.limit as i64;
        if scope.mode == FilterMode::Global {
            let sql = "SELECT id, timestamp, duration_ms, exit_code, command, cwd, session, hostname, shell, output
                       FROM history WHERE command LIKE ?1
                       ORDER BY timestamp DESC, id DESC LIMIT ?2";
            return self.query_entries(sql, params![like, limit]);
        }
        let (filter_col, filter_val) = match scope.mode {
            FilterMode::Host => ("hostname", scope.hostname),
            FilterMode::Session => ("session", scope.session),
            FilterMode::Directory => ("cwd", scope.cwd),
            FilterMode::Global => return Ok(Vec::new()),
        };
        let sql = format!(
            "SELECT id, timestamp, duration_ms, exit_code, command, cwd, session, hostname, shell, output
             FROM history
             WHERE command LIKE ?1 AND {filter_col} = ?2
             ORDER BY timestamp DESC, id DESC
             LIMIT ?3"
        );
        self.query_entries(&sql, params![like, filter_val, limit])
    }

    /// Прикрепляет вывод команды из PTY к последней подходящей записи в базе.
    ///
    /// Обновляет самую свежую запись с тем же текстом команды в окне ±10 с,
    /// чтобы не создавать дубликат рядом с записью от shell-хука.
    pub fn attach_output(
        &self,
        command: &str,
        timestamp: i64,
        output: &str,
    ) -> rusqlite::Result<bool> {
        let cmd = command.trim();
        if cmd.is_empty() || output.is_empty() {
            return Ok(false);
        }
        let changed = self.conn.execute(
            "UPDATE history SET output = ?1
             WHERE id = (
               SELECT id FROM history
               WHERE command = ?2 AND ABS(timestamp - ?3) <= 10
               ORDER BY timestamp DESC, id DESC LIMIT 1
             )",
            params![output, cmd, timestamp],
        )?;
        Ok(changed > 0)
    }

    /// Удаляет дубликаты от `zsh-import` и нормализует `host:user` -> `user@host`.
    pub fn dedupe_and_normalize(&self) -> rusqlite::Result<usize> {
        let removed = self.conn.execute(
            "DELETE FROM history WHERE session = 'zsh-import'
             AND EXISTS (
               SELECT 1 FROM history h2
               WHERE h2.session != 'zsh-import'
                 AND h2.command = history.command
                 AND ABS(h2.timestamp - history.timestamp) <= 2
             )",
            [],
        )?;
        self.conn.execute(
            "UPDATE history
             SET hostname = substr(hostname, instr(hostname, ':') + 1) || '@' || substr(hostname, 1, instr(hostname, ':') - 1)
             WHERE instr(hostname, ':') > 0 AND instr(hostname, '@') = 0",
            [],
        )?;
        Ok(removed)
    }

    /// Возвращает все запуски конкретной команды (`Inspect -> Runs`).
    pub fn runs_for(&self, command: &str, limit: usize) -> rusqlite::Result<Vec<HistoryEntry>> {
        let sql = "SELECT id, timestamp, duration_ms, exit_code, command, cwd, session, hostname, shell, output
                   FROM history WHERE command = ?1 ORDER BY timestamp DESC, id DESC LIMIT ?2";
        self.query_entries(sql, params![command, limit as i64])
    }

    /// Возвращает команды указанной сессии (`Inspect -> Session`).
    pub fn session_entries(
        &self,
        session: &str,
        limit: usize,
    ) -> rusqlite::Result<Vec<HistoryEntry>> {
        let sql = "SELECT id, timestamp, duration_ms, exit_code, command, cwd, session, hostname, shell, output
                   FROM history WHERE session = ?1 ORDER BY timestamp DESC, id DESC LIMIT ?2";
        self.query_entries(sql, params![session, limit as i64])
    }

    /// Считает общую статистику и топ частых команд (`Inspect -> Stats`).
    pub fn stats(&self, top_limit: usize) -> rusqlite::Result<HistoryStats> {
        let total = self.count()?;
        let unique_commands: i64 =
            self.conn
                .query_row("SELECT COUNT(DISTINCT command) FROM history", [], |r| {
                    r.get(0)
                })?;
        let succeeded: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM history WHERE exit_code = 0",
            [],
            |r| r.get(0),
        )?;
        let top_commands = self.top_commands(top_limit)?;
        Ok(HistoryStats {
            total,
            unique_commands,
            succeeded,
            top_commands,
        })
    }

    fn top_commands(&self, limit: usize) -> rusqlite::Result<Vec<(String, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT command, COUNT(*) AS cnt FROM history
             GROUP BY command ORDER BY cnt DESC, command ASC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect()
    }

    fn query_entries(
        &self,
        sql: &str,
        args: impl rusqlite::Params,
    ) -> rusqlite::Result<Vec<HistoryEntry>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(args, map_entry)?;
        rows.collect()
    }
}

fn build_like(query: &str, mode: SearchMode) -> String {
    match mode {
        SearchMode::FullText => format!("%{query}%"),
        SearchMode::Prefix => format!("{query}%"),
        SearchMode::Fuzzy => {
            let mut pat = String::from("%");
            for ch in query.chars() {
                pat.push(ch);
                pat.push('%');
            }
            pat
        }
    }
}

fn map_entry(r: &Row<'_>) -> rusqlite::Result<HistoryEntry> {
    Ok(HistoryEntry {
        id: r.get(0)?,
        timestamp: r.get(1)?,
        duration_ms: r.get(2)?,
        exit_code: r.get(3)?,
        command: r.get(4)?,
        cwd: r.get(5)?,
        session: r.get(6)?,
        hostname: r.get(7)?,
        shell: r.get(8)?,
        output: r.get(9)?,
    })
}

fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            timestamp INTEGER NOT NULL,
            duration_ms INTEGER NOT NULL DEFAULT 0,
            exit_code INTEGER NOT NULL DEFAULT 0,
            command TEXT NOT NULL,
            cwd TEXT NOT NULL DEFAULT '',
            session TEXT NOT NULL DEFAULT '',
            hostname TEXT NOT NULL DEFAULT '',
            shell TEXT NOT NULL DEFAULT '',
            output TEXT,
            UNIQUE(timestamp, cwd, command)
        );
        CREATE INDEX IF NOT EXISTS idx_history_ts ON history(timestamp DESC);
        CREATE INDEX IF NOT EXISTS idx_history_cmd ON history(command);",
    )
}

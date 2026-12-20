//! Состояние экрана: замеры, выбранная строка и режим. О терминале не знает.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use dimaster_config::{Monitor, TopLua, TopProcessInfo, config_dir};

use crate::actions::Target;
use crate::process::{self, Process};
use crate::rows::{Filter, Row, rows};
use crate::system::{self, System};

#[derive(Debug, Default, PartialEq)]
pub(crate) enum Mode {
    #[default]
    Table,
    Search,
    /// Постоянный фильтр (F4): не сбрасывается Esc в таблице.
    Filter,
    Help,
    /// Настройки (F2) с выбранной строкой.
    Setup(usize),
    /// Выбор колонки сортировки (F6) с выбранной строкой.
    Sort(usize),
    /// Ждёт подтверждения: сигнал и цели.
    Confirm(i32, Vec<Target>),
    /// Меню сигналов с выбранной строкой.
    Signals(usize),
    /// Подробности процесса: строки и прокрутка.
    Details(Vec<String>, usize),
}

fn users() -> HashMap<u32, String> {
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    process::users(&passwd)
}

/// Переключатели вида.
#[derive(Debug, Default)]
pub(crate) struct Flags {
    pub(crate) own_only: bool,
    pub(crate) reverse: bool,
    pub(crate) paused: bool,
    pub(crate) threads: bool,
}

/// Состояние системного монитора процессов.
pub struct App {
    pub(crate) config: Monitor,
    pub(crate) system: System,
    pub(crate) previous: System,
    pub(crate) processes: Vec<Process>,
    pub(crate) rows: Vec<Row>,
    pub(crate) users: HashMap<u32, String>,
    pub(crate) selected: usize,
    pub(crate) scroll: usize,
    // строк таблицы на экране
    pub(crate) page: usize,
    pub(crate) mode: Mode,
    pub(crate) tagged: HashSet<Target>,
    pub(crate) search: String,
    pub(crate) filter: String,
    pub(crate) flags: Flags,
    pub(crate) message: String,
    pub(crate) done: bool,
    pub(crate) taken: Instant,
    // секунды между двумя последними замерами
    pub(crate) elapsed: f64,
    page_size: u64,
    pub(crate) ticks_per_second: f64,
    pub(crate) lua: Option<TopLua>,
}

pub(crate) fn make_proc_info<'a>(
    p: &'a Process,
    users: &'a HashMap<u32, String>,
    total_mem: u64,
) -> TopProcessInfo<'a> {
    TopProcessInfo {
        pid: p.pid,
        parent: p.parent,
        user: users.get(&p.user).map_or("", String::as_str),
        nice: p.nice,
        threads: p.threads,
        memory: p.memory,
        cpu: p.cpu,
        mem: p.memory as f64 * 100.0 / total_mem.max(1) as f64,
        state: p.state,
        command: &p.command,
    }
}

fn sysconf(name: libc::c_int, fallback: u64) -> u64 {
    // SAFETY: sysconf только читает системную настройку
    let value = unsafe { libc::sysconf(name) };
    u64::try_from(value)
        .ok()
        .filter(|&v| v > 0)
        .unwrap_or(fallback)
}

fn load_top_lua(config: &mut Monitor) -> Option<TopLua> {
    let lua = config_dir().and_then(|d| TopLua::load(&d))?;
    if let Some(cols) = lua.columns(&config.columns) {
        config.columns = cols;
    }
    Some(lua)
}

fn empty_app(config: Monitor, lua: Option<TopLua>) -> App {
    App {
        config,
        lua,
        system: System::default(),
        previous: System::default(),
        processes: Vec::new(),
        rows: Vec::new(),
        users: users(),
        selected: 0,
        scroll: 0,
        page: 1,
        mode: Mode::Table,
        tagged: HashSet::new(),
        search: String::new(),
        filter: String::new(),
        flags: Flags::default(),
        message: String::new(),
        done: false,
        taken: Instant::now(),
        elapsed: 0.0,
        page_size: sysconf(libc::_SC_PAGESIZE, 4096),
        ticks_per_second: sysconf(libc::_SC_CLK_TCK, 100) as f64,
    }
}

impl App {
    /// Создаёт монитор с указанной конфигурацией и сразу снимает первый замер.
    pub fn new(mut config: Monitor) -> Self {
        let lua = load_top_lua(&mut config);
        let mut app = empty_app(config, lua);
        app.flags.threads = app.config.threads;
        app.flags.reverse = app.config.reverse;
        app.flags.own_only = app.config.own_only;
        app.refresh();
        app
    }

    pub(crate) fn proc_info<'a>(&'a self, p: &'a Process) -> TopProcessInfo<'a> {
        make_proc_info(p, &self.users, self.system.memory.0)
    }

    // доля процессора считается по приросту тиков с прошлого замера
    fn load(&mut self, mut now: Vec<Process>) {
        let before: HashMap<(i32, u64), u64> = self
            .processes
            .iter()
            .map(|p| ((p.pid, p.started), p.ticks))
            .collect();
        let scale = 100.0 / (self.ticks_per_second * self.elapsed.max(0.001));
        for process in &mut now {
            let old = before.get(&(process.pid, process.started));
            process.cpu = old.map_or(0.0, |&t| process.ticks.saturating_sub(t) as f64 * scale);
        }
        self.processes = now;
    }

    pub(crate) fn refresh(&mut self) {
        let chosen = self.current().map(|p| p.pid);
        self.elapsed = self.taken.elapsed().as_secs_f64();
        self.taken = Instant::now();
        self.previous = std::mem::replace(&mut self.system, system::sample());
        let mut now = process::all(self.page_size);
        if self.flags.threads {
            let extra = process::threads(&now, self.page_size);
            now.extend(extra);
        }
        self.load(now);
        // отметки завершившихся не переходят на новые процессы
        let alive: HashSet<Target> = self.processes.iter().map(|p| (p.pid, p.started)).collect();
        self.tagged.retain(|t| alive.contains(t));
        self.arrange();
        self.follow(chosen);
    }

    pub(crate) fn arrange(&mut self) {
        // SAFETY: getuid не может завершиться ошибкой
        let own = self.flags.own_only.then(|| unsafe { libc::getuid() });
        let active_text = if !self.filter.is_empty() {
            &self.filter
        } else {
            &self.search
        };
        let filter = Filter {
            text: active_text,
            user: own,
            sort: &self.config.sort,
            reverse: self.flags.reverse,
            tree: self.config.tree,
        };
        self.rows = rows(&self.processes, &filter);
        if let Some(lua) = &self.lua {
            let total = self.system.memory.0;
            self.rows.retain(|&(i, _)| {
                lua.filter(&make_proc_info(&self.processes[i], &self.users, total))
            });
        }
        self.selected = self.selected.min(self.rows.len().saturating_sub(1));
    }

    // выделение остаётся на том же процессе, куда бы он ни переехал
    fn follow(&mut self, pid: Option<i32>) {
        let found = self
            .rows
            .iter()
            .position(|r| Some(self.processes[r.0].pid) == pid);
        if let Some(index) = found.filter(|_| self.selected > 0) {
            self.selected = index;
        }
    }

    pub(crate) fn current(&self) -> Option<&Process> {
        self.rows.get(self.selected).map(|r| &self.processes[r.0])
    }
}

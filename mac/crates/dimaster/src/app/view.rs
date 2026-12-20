//! Состояние открытого окна терминала.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::platform::{ModifiersState, PhysicalPosition, PhysicalSize, Window};
use dimaster_config::{Config, Plugins};
use dimaster_font::FontSystem;
use dimaster_grid::{Match, Size, Terminal};
use dimaster_pty::WindowSize;
use dimaster_render::Renderer;

use crate::app::session::{Launch, Output, Session};
use crate::app::shared::{Held, Signals};
use crate::assist::signals::Ringer;
use crate::assist::smart::Assist;
use crate::assist::status::Status;
use crate::assist::syntax::CommandCache;
use crate::input::clipboard::{Clipboard, Target};
use crate::input::keymap::KeyState;
use crate::input::mod_keys::ModTracker;
use crate::input::pointer::Pointer;
use crate::input::select::Selecting;
use crate::integration::desktop;
use crate::integration::plugin_runtime::Hooks;
use crate::integration::spawn::SpawnManager;
use crate::modes::Mode;
use crate::storage::history_store::AssistStore;
use crate::storage::settings;
use crate::ui::animate::Animator;
use crate::ui::notice::Notice;
use crate::ui::skins::Look;

// заголовок, каталог и активный экран на прошлом пробуждении
#[derive(Debug, Default)]
struct Seen {
    title: String,
    cwd: Option<String>,
    alternate: bool,
    mode: &'static str,
    selection: String,
}

/// Окно, эмулятор и shell.
pub(crate) struct View {
    pub(crate) window: Arc<Window>,
    pub(crate) renderer: Renderer,
    pub(crate) fonts: FontSystem,
    pub(crate) config: Config,
    // прибавка к кеглю в пунктах от Ctrl+плюс/минус
    pub(crate) zoom: f32,
    // кегль на экране: из настроек или подобранный под ширину
    pub(crate) shown_points: f32,
    // последний поиск, чтобы `n` и `N` работали после закрытия строки поиска
    pub(crate) last_search: (String, bool),
    pub(crate) config_error: bool,
    pub(crate) term: Held,
    // переиспользуемый снимок видимых строк: prepare() работает без удержания Mutex<Terminal>
    pub(crate) frame_term: Terminal,
    signals: Arc<Signals>,
    // что окно видело в прошлый раз: по этому замечаются перемены
    seen: Seen,
    // None, пока размер окна не устоялся
    pub(crate) session: Option<Session>,
    args: Vec<String>,
    start_at: Instant,
    pub(crate) modifiers: ModifiersState,
    // на сколько строк отмотана история
    pub(crate) scroll: usize,
    // мост к экранным дикторам; None, пока окно не создано с адаптером
    pub(crate) access: Option<crate::ui::access::Access>,
    pub(crate) pointer: Pointer,
    // когда программа включила синхронизированный вывод
    sync_since: Option<Instant>,
    // когда показать следующий кадр анимации
    pub(crate) animate_at: Option<Instant>,
    pub(crate) last_draw: Option<Instant>,
    pub(crate) clipboard: Clipboard,
    pub(crate) notice: Notice,
    pub(crate) selecting: Selecting,
    // текст, который пользователь набирает в IME
    pub(crate) preedit: String,
    pub(crate) mode: Mode,
    pub(crate) animator: Animator,
    pub(crate) focused: bool,
    // ссылка под указателем при зажатом Ctrl
    pub(crate) hover_link: Option<Match>,
    pub(crate) hover_uri: Option<String>,
    /// Нажата кнопка закрытия своей рамки.
    pub(crate) closing: bool,
    pub(crate) keymap: KeyState,
    pub(crate) mod_tracker: ModTracker,
    pub(crate) ringer: Ringer,
    pub(crate) assist: Assist,
    pub(crate) status: Status,
    pub(crate) syntax: CommandCache,
    pub(crate) history_store: AssistStore,
    // обычные настройки, пока включена презентация
    pub(crate) normal_config: Option<Config>,
    pub(crate) plugins: Option<Plugins>,
    pub(crate) plugin_depth: u8,
    pub(crate) hooks: Hooks,
    pub(crate) spawns: SpawnManager,
    pub(crate) look: Look,
    pub(crate) socket: Option<PathBuf>,
    // каталог восстановленной сессии
    pub(crate) start_directory: Option<PathBuf>,
    // не закрывать окно после завершения команды (--hold)
    pub(crate) hold: bool,
    pub(crate) saved_at: Instant,
    pub(crate) wake: Arc<dyn Fn() + Send + Sync>,
}

fn grid_size(window: &Window, fonts: &FontSystem, config: &Config, bar: u32) -> Size {
    let size = window.inner_size();
    let metrics = fonts.metrics();
    let padding = config.padding;
    let reserved = settings::title_height(config, metrics.cell_height) + bar;
    let height = size.height.saturating_sub(reserved);
    let cells = |pixels: u32, pad: u32, cell: u32| (pixels.saturating_sub(pad * 2) / cell) as usize;
    Size {
        rows: cells(height, padding.1, metrics.cell_height).max(1),
        cols: cells(size.width, padding.0, metrics.cell_width).max(2),
    }
}

fn window_size(size: Size) -> WindowSize {
    let clamp = |v: usize| u16::try_from(v).unwrap_or(u16::MAX);
    WindowSize {
        rows: clamp(size.rows),
        cols: clamp(size.cols),
    }
}

impl View {
    pub(crate) fn new(
        window: Arc<Window>,
        renderer: Renderer,
        fonts: FontSystem,
        config: Config,
        args: &[String],
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let term = Terminal::new(grid_size(&window, &fonts, &config, 0));
        window.request_redraw();
        let mut view = Self::initial(window, renderer, fonts, config, term, args, Arc::new(wake));
        view.apply_to_terminal();
        view.apply_shaders();
        view
    }

    // все поля в начальном состоянии: плоское перечисление без логики
    #[allow(clippy::too_many_lines)]
    fn initial(
        window: Arc<Window>,
        renderer: Renderer,
        fonts: FontSystem,
        config: Config,
        term: Terminal,
        args: &[String],
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            window,
            renderer,
            fonts,
            shown_points: config.font_size,
            config,
            zoom: 0.0,
            last_search: Default::default(),
            config_error: false,
            frame_term: {
                let mut t = Terminal::new(Size { rows: 1, cols: 2 });
                t.set_history_limit(0);
                t
            },
            term: Held::new(term),
            signals: Arc::default(),
            seen: Seen::default(),
            session: None,
            args: args.to_vec(),
            start_at: Instant::now() + dimaster_limits::START_SETTLE_MS.millis(),
            modifiers: ModifiersState::empty(),
            scroll: 0,
            access: None,
            pointer: Pointer::default(),
            sync_since: None,
            animate_at: None,
            last_draw: None,
            clipboard: Clipboard::new(),
            notice: Notice::default(),
            selecting: Selecting::default(),
            preedit: String::new(),
            mode: Mode::Normal,
            animator: Animator::new(Instant::now()),
            focused: true,
            hover_link: None,
            hover_uri: None,
            closing: false,
            keymap: KeyState::default(),
            mod_tracker: ModTracker::default(),
            ringer: Ringer::default(),
            assist: Assist::default(),
            status: Status::default(),
            syntax: CommandCache::default(),
            history_store: AssistStore::load(),
            normal_config: None,
            plugins: None,
            plugin_depth: 0,
            hooks: Hooks::default(),
            spawns: SpawnManager::default(),
            look: Look::saved(),
            socket: None,
            start_directory: None,
            hold: false,
            saved_at: Instant::now(),
            wake,
        }
    }

    pub(crate) fn title_height(&self) -> u32 {
        settings::title_height(&self.config, self.fonts.metrics().cell_height)
    }

    fn grid_size(&self) -> Size {
        grid_size(
            &self.window,
            &self.fonts,
            &self.config,
            self.status_height(),
        )
    }

    /// Запускает shell, когда размер устоялся: иначе программы из автозапуска
    /// (fastfetch) печатают под временную ширину.
    ///
    /// Возвращает момент, в который нужно вызвать метод снова.
    pub(crate) fn start_when_settled(&mut self) -> io::Result<Option<Instant>> {
        if self.session.is_some() {
            return Ok(None);
        }
        if Instant::now() < self.start_at {
            return Ok(Some(self.start_at));
        }
        // shell должен сразу получить ширину с уже подобранным шрифтом
        self.fit_font(self.window.inner_size().width);
        let size = self.grid_size();
        self.term.resize(size);
        let wake = self.wake.clone();
        let output = Output {
            terminal: self.term.share(),
            signals: self.signals.clone(),
            wake: Box::new(move || wake()),
        };
        let launch = Launch {
            integrate: self.config.smart.integration,
            env: &settings::shell_env(&self.config),
            args: &self.args,
            term_name: &self.config.term,
            directory: self.start_directory.as_deref(),
            socket: self.socket.as_deref(),
        };
        self.session = Some(Session::spawn(&launch, window_size(size), output)?);
        Ok(None)
    }

    pub(crate) fn send(&self, bytes: Vec<u8>) {
        if let Some(session) = &self.session {
            session.send(bytes);
        }
    }

    /// Реагирует на разобранный вывод. `false` — shell завершился.
    pub(crate) fn on_output(&mut self) -> bool {
        // сначала принять новости: порция, пришедшая позже, разбудит снова
        if self.signals.take() {
            return false;
        }
        self.deliver_requests();
        self.notice_changes();
        self.after_output();
        self.check_commands();
        self.check_bell();
        self.update_pointer_icon();
        self.refresh();
        self.publish_access();
        true
    }

    // то, о чём программы просят окно: буфер обмена и уведомления
    fn deliver_requests(&mut self) {
        for (primary, text) in self.term.take_clipboard_writes() {
            if self.config.clipboard_write {
                let target = if primary {
                    Target::Primary
                } else {
                    Target::Clipboard
                };
                let _ = self.clipboard.set(target, text);
            }
        }
        for (title, body) in self.term.take_notifications() {
            desktop::notify(&title, &body);
            self.emit("notification", &body);
        }
    }

    fn notice_changes(&mut self) {
        if self.term.is_alternate() != self.seen.alternate {
            self.seen.alternate = self.term.is_alternate();
            self.selecting.clear();
        }
        if self.term.title() != self.seen.title {
            self.seen.title = self.term.title().to_owned();
            self.update_title();
            let title = self.seen.title.clone();
            self.emit("title", &title);
        }
        if self.term.cwd() != self.seen.cwd.as_deref() {
            self.seen.cwd = self.term.cwd().map(str::to_owned);
            let cwd = self.seen.cwd.clone().unwrap_or_default();
            if !cwd.is_empty() {
                self.history_store
                    .bump_dir(std::path::Path::new(&cwd), self.config.tuning.history_dirs);
            }
            self.emit("cwd", &cwd);
        }
    }

    // новые строки меняют найденное и положение ссылок
    fn after_output(&mut self) {
        if let Mode::Search(search) = &mut self.mode {
            let current = search.current;
            search.update(&self.term);
            search.current = current.min(search.matches.len().saturating_sub(1));
        }
        self.hover_link = None;
        self.eval_output_hooks();
    }

    pub(crate) fn sync_mode_selection_events(&mut self) {
        let mode = self.mode.name();
        if mode != self.seen.mode {
            self.seen.mode = mode;
            self.emit("mode", mode);
        }
        let sel = self
            .selecting
            .selection
            .map(|s| self.term.selected_text(s))
            .unwrap_or_default();
        if sel != self.seen.selection {
            self.seen.selection = sel.clone();
            self.emit("selection", &sel);
        }
    }

    /// Запрашивает кадр, если программа не просила подождать (режим 2026).
    ///
    /// Возвращает крайний срок, к которому кадр нужно показать принудительно.
    pub(crate) fn refresh(&mut self) -> Option<Instant> {
        if self.term.modes().synchronized {
            let since = *self.sync_since.get_or_insert_with(Instant::now);
            if since.elapsed() < dimaster_limits::SYNC_UPDATE_MS.millis() {
                return Some(since + dimaster_limits::SYNC_UPDATE_MS.millis());
            }
        }
        if self.sync_since.take().is_some() || !self.term.modes().synchronized {
            self.window.request_redraw();
        }
        None
    }

    /// Когда цикл событий должен проснуться сам: синхронный вывод или анимация.
    pub(crate) fn refresh_deadline(&mut self) -> Option<Instant> {
        if self.animate_at.is_some_and(|at| at <= Instant::now()) {
            self.animate_at = None;
            self.window.request_redraw();
        }
        let drag = self.drag_scroll_step();
        let sync = self.sync_since.and_then(|_| self.refresh());
        let timers = self.run_timers();
        let mod_tap = self.tick_mod_tap(Instant::now());
        [sync, self.animate_at, drag, timers, mod_tap]
            .into_iter()
            .flatten()
            .min()
    }

    // ближайшее из: кадр картинки, шаг анимации, мигание
    pub(crate) fn schedule_animation(&mut self) {
        let now = Instant::now();
        // не чаще 60 кадров в секунду, даже если задержки в файле нулевые
        let picture = self
            .renderer
            .next_frame()
            .map(|w| now + w.max(dimaster_limits::MIN_WAKE_MS.millis()));
        let glow = self
            .assist
            .glow_since
            .map(|_| now + dimaster_limits::REDRAW_WAIT_MS.millis());
        let mut effects = self.config.effects;
        effects.smooth_scroll &= self.config.renderer.smooth_scroll;
        let motion = self.animator.next_frame(effects, self.focused, now);
        // кадр, который погасит вспышку звонка
        let flash = self
            .ringer
            .since
            .map(|t| t + Duration::from_millis(self.config.tuning.bell_flash))
            .filter(|&t| t > now);
        let notice = self.notice.expires(now);
        self.animate_at = [picture, motion, glow, flash, notice]
            .into_iter()
            .flatten()
            .min();
    }

    // номера строк изменились: поиск повторяется, vi-курсор теряет смысл
    fn mode_after_resize(&mut self) {
        self.hover_link = None;
        match &mut self.mode {
            Mode::Search(search) => search.update(&self.term),
            Mode::Vi(_) => self.mode = Mode::Normal,
            Mode::Hint(_) | Mode::Minimap(_) => self.mode = Mode::Normal,
            Mode::Normal
            | Mode::Palette(_)
            | Mode::History(_)
            | Mode::Picker(_)
            | Mode::Skins(_)
            | Mode::Paste(_)
            | Mode::Rebind(_)
            | Mode::CloseConfirm
            | Mode::LuaConfirm { .. } => {}
        }
    }

    pub(crate) fn set_preedit(&mut self, text: String) {
        self.preedit = text;
        self.place_ime_window();
        self.window.request_redraw();
    }

    // окно кандидатов IME должно появляться у курсора
    fn place_ime_window(&self) {
        let (metrics, cursor) = (self.fonts.metrics(), self.term.cursor());
        let at = |cells: usize, size: u32, pad: u32| pad + cells as u32 * size;
        let x = at(cursor.col, metrics.cell_width, self.config.padding.0);
        let y = at(cursor.row, metrics.cell_height, self.config.padding.1) + self.content_top();
        let size = PhysicalSize::new(metrics.cell_width, metrics.cell_height);
        self.window
            .set_ime_cursor_area(PhysicalPosition::new(x, y), size);
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
        self.fit_font(width);
        let size = self.grid_size();
        let grid_changed = {
            let screen = self.term.screen();
            let cur_rows = screen.rows().len();
            let cur_cols = screen.rows().first().map_or(0, |r| r.cells.len());
            size.rows != cur_rows || size.cols != cur_cols
        };
        if grid_changed {
            self.apply_grid_resize(size);
        }
        self.window.request_redraw();
    }

    // полный reflow и SIGWINCH нужны только при реальной смене числа строк/колонок
    fn apply_grid_resize(&mut self, size: Size) {
        self.term.resize(size);
        // после переразбиения номера строк другие
        self.mode_after_resize();
        self.selecting.clear();
        self.scroll = 0;
        let metrics = self.fonts.metrics();
        self.term
            .set_cell_pixels(metrics.cell_width as usize, metrics.cell_height as usize);
        match &self.session {
            Some(session) => session.resize(window_size(size)),
            None => self.start_at = Instant::now() + dimaster_limits::START_SETTLE_MS.millis(),
        }
        self.redraw_canvas();
        self.emit("resize", &format!("{}x{}", size.cols, size.rows));
    }

    /// Ввод пользователя всегда возвращает вид к последней строке.
    pub(crate) fn type_bytes(&mut self, bytes: Vec<u8>) {
        if self.config.mouse_hide_while_typing {
            self.window.set_cursor_visible(false);
        }
        self.animator.restart_blink(Instant::now());
        self.scroll = 0;
        self.selecting.clear();
        self.send(bytes);
        self.window.request_redraw();
    }

    pub(crate) fn scroll_by(&mut self, lines: isize) {
        let max = self.term.screen().history_len();
        let old = self.scroll;
        self.scroll = self.scroll.saturating_add_signed(lines).min(max);
        let height = self.fonts.metrics().cell_height as f32;
        let moved = self.scroll as f32 - old as f32;
        if self.config.effects.smooth_scroll && self.config.renderer.smooth_scroll {
            self.animator.scroll(
                -moved * height,
                height * dimaster_limits::SMOOTH_SCROLL_ROWS.get() as f32,
            );
        }
        self.window.request_redraw();
    }

    pub(crate) fn cell_at(&self, x: f64, y: f64) -> (usize, usize) {
        let metrics = self.fonts.metrics();
        let size = self.grid_size();
        let index = |position: f64, pad: u32, cell: u32, count: usize| {
            let offset = (position - f64::from(pad)).max(0.0);
            ((offset / f64::from(cell)) as usize).min(count - 1)
        };
        (
            index(x, self.config.padding.0, metrics.cell_width, size.cols),
            index(
                y - f64::from(self.content_top()),
                self.config.padding.1,
                metrics.cell_height,
                size.rows,
            ),
        )
    }

    pub(crate) fn focus(&mut self, focused: bool) {
        self.emit("focus", if focused { "true" } else { "false" });
        self.focused = focused;
        if !focused {
            self.mod_tracker.clear();
        }
        if focused {
            self.assist.glow_since = None;
        }
        self.animator.restart_blink(Instant::now());
        self.window.request_redraw();
        if self.term.modes().focus_events {
            let report: &[u8] = if focused { b"\x1b[I" } else { b"\x1b[O" };
            self.send(report.to_vec());
        }
    }
}

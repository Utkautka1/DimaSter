//! Окно: связывает нативные события Wayland/X11, сессию и рендер.

pub(crate) mod cli;
pub(crate) mod headless;
pub(crate) mod reload;
pub(crate) mod session;
pub(crate) mod setup;
pub(crate) mod shared;
pub(crate) mod view;

use dimaster_i18n::t;
use std::error::Error;
use std::sync::Arc;
use std::sync::OnceLock;

use dimaster_config::{Config, Decorations, SpawnResult};
use dimaster_font::FontSystem;
use dimaster_render::Renderer;

use crate::platform::{
    ActiveEventLoop, ApplicationHandler, ControlFlow, ElementState, EventLoop, EventLoopProxy, Ime,
    MouseButton, MouseScrollDelta, PhysicalSize, Window, WindowEvent, WindowId,
};
use crate::ui::access::Access;
#[cfg(target_os = "linux")]
use crate::ui::access::AccessEvent;

use crate::app::view::View;
use crate::assist::sensors::Facts;
use crate::integration::remote::{self, Request, Server};
use crate::storage::restore::take_saved;
use crate::storage::settings;
use crate::storage::store::Saved;

/// События из фоновых потоков.
#[derive(Debug)]
pub(crate) enum Wake {
    /// Есть вывод shell или нужен повторный кадр.
    Output,
    ConfigChanged,
    /// Команда из `dimaster ctl`.
    Remote(Request),
    /// Свежие данные для виджетов.
    Facts(Facts),
    /// Запрос экранного диктора.
    #[cfg(target_os = "linux")]
    Access(AccessEvent),
    /// Результат фонового процесса `dimaster.spawn`.
    SpawnDone {
        id: u64,
        result: SpawnResult,
    },
}

/// Открывает окно и работает, пока оно или shell не закроются.
// задаётся один раз из командной строки до создания окна
static CLASS: OnceLock<String> = OnceLock::new();

/// app_id окна (WM_CLASS в X11) вместо `dimaster`.
pub(crate) fn set_class(name: &str) {
    let _ = CLASS.set(name.to_owned());
}

fn class() -> &'static str {
    CLASS.get().map_or("dimaster", String::as_str)
}

// сохранённый файл настроек будит окно, остальное делает View::reload
fn watch_settings(proxy: &EventLoopProxy<Wake>, config: &Config) {
    let changed = proxy.clone();
    let wake = move || {
        let _ = changed.send_event(Wake::ConfigChanged);
    };
    crate::storage::config_watch::start(wake, &config.editing);
}

pub(crate) fn run(
    args: Vec<String>,
    config: Config,
    restorable: bool,
    flags: cli::LaunchFlags,
) -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::<Wake>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    watch_settings(&proxy, &config);
    let mut app = create_app(args, config, proxy, restorable, flags);
    event_loop.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

fn create_app(
    args: Vec<String>,
    config: Config,
    proxy: EventLoopProxy<Wake>,
    restorable: bool,
    flags: cli::LaunchFlags,
) -> App {
    let control = proxy.clone();
    let server = config
        .remote_control
        .then(|| {
            remote::listen(move |r| {
                let _ = control.send_event(Wake::Remote(r));
            })
        })
        .flatten();
    let others = remote::live_sockets().len() > usize::from(server.is_some());
    let restore = (restorable && config.restore_session)
        .then(|| take_saved(others))
        .flatten();
    App {
        args,
        config,
        proxy,
        view: None,
        error: None,
        server,
        restore,
        flags,
    }
}

fn chosen_renderer(
    config: &Config,
    event_loop: &ActiveEventLoop,
    window: &Arc<Window>,
) -> Result<Renderer, Box<dyn Error>> {
    dimaster_render::init_atlas_size(config.renderer.glyphs.atlas_size);
    if !config.cpu_render || config.renderer.active == "gpu" {
        return renderer(event_loop, window);
    }
    let mut r = cpu_renderer(event_loop, window)?;
    let custom_name = config
        .renderer
        .custom_renderer
        .as_deref()
        .or_else(|| config.renderer.active.strip_prefix("lua:"));
    if let (Some(name), Some(dir)) = (custom_name, dimaster_config::config_dir()) {
        match dimaster_config::LuaFrameRenderer::load(&dir, name) {
            Ok(lua_r) => r.set_custom_renderer(Some(Box::new(lua_r))),
            Err(e) => log::error!("Не удалось загрузить Lua-рендерер '{name}': {e}"),
        }
    }
    Ok(r)
}

// wgpu не создаётся вовсе: драйвер и libLLVM не попадают в процесс
fn cpu_renderer(
    event_loop: &ActiveEventLoop,
    window: &Arc<Window>,
) -> Result<Renderer, Box<dyn Error>> {
    let size = window.inner_size();
    let display = event_loop.owned_display_handle();
    let size = (size.width, size.height);
    Ok(Renderer::cpu(display, window.clone(), size)?)
}

#[cfg(feature = "gpu")]
fn renderer(
    event_loop: &ActiveEventLoop,
    window: &Arc<Window>,
) -> Result<Renderer, Box<dyn Error>> {
    let size = window.inner_size();
    let display = event_loop.owned_display_handle();
    Ok(Renderer::gpu(
        display,
        window.clone(),
        (size.width, size.height),
    )?)
}

#[cfg(not(feature = "gpu"))]
fn renderer(
    event_loop: &ActiveEventLoop,
    window: &Arc<Window>,
) -> Result<Renderer, Box<dyn Error>> {
    cpu_renderer(event_loop, window)
}

struct App {
    args: Vec<String>,
    config: Config,
    proxy: EventLoopProxy<Wake>,
    view: Option<View>,
    // ошибка запуска: цикл событий сам вернуть её не может
    error: Option<Box<dyn Error>>,
    // слежение за конфигом живо, пока жив объект
    // сокет живёт вместе с приложением
    server: Option<Server>,
    restore: Option<Saved>,
    flags: cli::LaunchFlags,
}

impl App {
    fn open(&self, event_loop: &ActiveEventLoop) -> Result<View, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title(self.flags.title.as_deref().unwrap_or("DimaSter"))
            // адаптер доступности нужно создать до первого показа окна
            .with_visible(false)
            .with_window_icon(window_icon())
            .with_decorations(self.config.window.frame() == Decorations::System)
            .with_transparent(true)
            .with_blur(self.config.window.blur)
            // app_id нужен правилам окон композитора
            .with_name(class(), "dimaster");
        let window = event_loop.create_window(attributes)?;
        window.set_visible(true);
        window.set_ime_allowed(true);
        let config = self.config.clone();
        let renderer = chosen_renderer(&config, event_loop, &window)?;
        let fonts = settings::fonts(&config, window.scale_factor())?;
        let proxy = self.proxy.clone();
        let wake = move || {
            let _ = proxy.send_event(Wake::Output);
        };
        // окну со своим классом размер задаёт правило композитора
        if CLASS.get().is_none() {
            request_size(&window, &config, &fonts);
        }
        let mut view = View::new(window, renderer, fonts, config, &self.args, wake);
        self.apply_launch_flags(&mut view);
        view.access = Some(Access::with_proxy(self.proxy.clone()));
        Ok(view)
    }

    fn apply_launch_flags(&self, view: &mut View) {
        if self.flags.fullscreen {
            view.window
                .set_fullscreen(Some(crate::platform::Fullscreen::Borderless(None)));
        }
        view.hold = self.flags.hold;
        if let Some(dir) = &self.flags.directory {
            view.start_directory = Some(dir.clone());
        }
    }
}

impl App {
    // последнее окно сохраняет сессию, остальные считаются закрытыми намеренно
    // кнопка мыши может нажать крестик своей рамки
    fn mouse(&mut self, event_loop: &ActiveEventLoop, state: ElementState, button: MouseButton) {
        let Some(view) = &mut self.view else { return };
        view.pointer_button(state, button);
        if view.closing {
            self.close(event_loop);
        }
    }

    fn close(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(view) = &mut self.view {
            view.emit("close", "");
            let own = usize::from(self.server.is_some());
            view.close_session(remote::live_sockets().len() <= own);
        }
        event_loop.exit();
    }
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(mut view) => {
                view.socket = self.server.as_ref().map(|s| s.path.clone());
                if let Some(saved) = self.restore.take() {
                    view.restore(saved);
                }
                let spawn_proxy = self.proxy.clone();
                view.spawns.set_sink(move |id, result| {
                    let _ = spawn_proxy.send_event(Wake::SpawnDone { id, result });
                });
                view.load_plugins();
                let proxy = self.proxy.clone();
                view.start_sensors(move |facts| proxy.send_event(Wake::Facts(facts)).is_ok());
                self.view = Some(view);
            }
            Err(e) => {
                log::error!("{}", t!("Не удалось открыть окно: {error}", error = e));
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(view) = locked(&mut self.view) else {
            return;
        };
        view.autosave();
        match view.start_when_settled() {
            Ok(Some(at)) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            Ok(None) => {
                let flow = view.refresh_deadline();
                event_loop.set_control_flow(flow.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
            }
            Err(e) => {
                log::error!("{}", t!("Не удалось запустить shell: {error}", error = e));
                self.error = Some(e.into());
                event_loop.exit();
            }
        }
        // перед сном терминал отдаётся потоку разбора
        view.term.release();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Wake) {
        let Some(view) = locked(&mut self.view) else {
            return;
        };
        match event {
            Wake::ConfigChanged => {
                // плагины перезагружаются и заново ставят своё
                view.hooks.overrides.clear();
                view.reload();
                view.load_plugins();
            }
            Wake::Remote(request) => view.remote(request),
            Wake::Facts(facts) => view.receive_facts(facts),
            #[cfg(target_os = "linux")]
            Wake::Access(event) => view.access_event(&event),
            Wake::SpawnDone { id, result } => view.on_spawn_done(id, result),
            // shell завершился сам — восстанавливать нечего (кроме --hold)
            Wake::Output if !view.on_output() => {
                if !view.hold {
                    view.close_session(false);
                    event_loop.exit();
                }
            }
            Wake::Output => {}
        }
        release(&mut self.view);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(view) = locked(&mut self.view) else {
            return;
        };
        view.access_window_event(&event);
        match event {
            WindowEvent::CloseRequested if view.request_close() => self.close(event_loop),
            WindowEvent::RedrawRequested => view.draw(),
            WindowEvent::Resized(size) => view.resize(size.width, size.height),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => view.rescale(scale_factor),
            WindowEvent::ModifiersChanged(mods) => view.modifiers = mods.state(),
            WindowEvent::KeyboardInput { event, .. } => {
                view.key(&event);
                if view.closing {
                    self.close(event_loop);
                }
            }
            WindowEvent::Ime(Ime::Preedit(text, _)) => view.set_preedit(text),
            WindowEvent::Ime(Ime::Commit(text)) => view.type_bytes(text.into_bytes()),
            WindowEvent::MouseWheel { delta, .. } => view.wheel(lines(delta)),
            WindowEvent::Focused(focused) => view.focus(focused),
            WindowEvent::CursorMoved { position, .. } => view.pointer_moved(position.x, position.y),
            WindowEvent::MouseInput { state, button, .. } => self.mouse(event_loop, state, button),
            _ => {}
        }
        release(&mut self.view);
    }
}

fn window_icon() -> Option<()> {
    None
}

// каждый обработчик начинает с захвата терминала
fn locked(view: &mut Option<View>) -> Option<&mut View> {
    let view = view.as_mut()?;
    view.term.acquire();
    Some(view)
}

// отдаёт терминал потоку разбора сразу после события, не дожидаясь about_to_wait
fn release(view: &mut Option<View>) {
    if let Some(view) = view.as_mut() {
        view.term.release();
    }
}

// начальный размер из настроек; тайловый композитор вправе его не принять
fn request_size(window: &Window, config: &Config, fonts: &FontSystem) {
    let (Some(columns), Some(rows)) = (config.window.columns, config.window.rows) else {
        return;
    };
    let metrics = fonts.metrics();
    let width = columns * metrics.cell_width + config.padding.0 * 2;
    let height = rows * metrics.cell_height
        + config.padding.1 * 2
        + settings::title_height(config, metrics.cell_height);
    let _ = window.request_inner_size(PhysicalSize::new(width, height));
}

// положительное значение — прокрутка к истории
fn lines(delta: MouseScrollDelta) -> f64 {
    match delta {
        MouseScrollDelta::LineDelta(_, y) => f64::from(y),
        // тачпад отдаёт пиксели; 20 px ≈ одна строка
        MouseScrollDelta::PixelDelta(position) => position.y / 60.0,
    }
}

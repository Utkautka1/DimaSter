//! Окно: связывает события winit, сессию и рендер.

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

use accesskit_winit::Adapter;
use dimaster_config::{Config, Decorations, SpawnResult};
use dimaster_font::FontSystem;
use dimaster_render::{Renderer, wgpu};
use winit::application::ApplicationHandler;

use crate::ui::access::Access;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::window::{Icon, Window, WindowId};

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
    Access(accesskit_winit::Event),
    /// Результат фонового процесса `dimaster.spawn`.
    SpawnDone {
        id: u64,
        result: SpawnResult,
    },
}

impl From<accesskit_winit::Event> for Wake {
    fn from(event: accesskit_winit::Event) -> Self {
        Self::Access(event)
    }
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
    let wake = move || drop(changed.send_event(Wake::ConfigChanged));
    crate::storage::config_watch::start(wake, &config.editing);
}

pub(crate) fn run(
    args: Vec<String>,
    config: Config,
    restorable: bool,
) -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::<Wake>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    watch_settings(&proxy, &config);
    let control = proxy.clone();
    let server = config
        .remote_control
        .then(|| remote::listen(move |r| drop(control.send_event(Wake::Remote(r)))))
        .flatten();
    let others = remote::live_sockets().len() > usize::from(server.is_some());
    // команда после -e восстановления не требует
    let restore = (restorable && config.restore_session)
        .then(|| take_saved(others))
        .flatten();
    let mut app = App {
        args,
        config,
        proxy,
        view: None,
        error: None,
        server,
        restore,
    };
    event_loop.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

fn chosen_renderer(
    config: &Config,
    event_loop: &ActiveEventLoop,
    window: &Arc<Window>,
) -> Result<Renderer, Box<dyn Error>> {
    if config.cpu_render {
        cpu_renderer(event_loop, window)
    } else {
        renderer(event_loop, window)
    }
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

// OpenGL подгружается, только если Vulkan не нашёлся: оба сразу — это лишние
// ~20 МБ памяти на каждое окно
fn renderer(
    event_loop: &ActiveEventLoop,
    window: &Arc<Window>,
) -> Result<Renderer, Box<dyn Error>> {
    // явный выбор пользователя через WGPU_BACKEND не переопределяется
    if std::env::var_os("WGPU_BACKEND").is_none() {
        match renderer_with(event_loop, window, wgpu::Backends::VULKAN) {
            Ok(renderer) => return Ok(renderer),
            Err(e) => log::warn!(
                "{}",
                t!("Vulkan недоступен, пробуем OpenGL: {error}", error = e)
            ),
        }
    }
    renderer_with(event_loop, window, wgpu::Backends::all())
}

fn renderer_with(
    event_loop: &ActiveEventLoop,
    window: &Arc<Window>,
    backends: wgpu::Backends,
) -> Result<Renderer, Box<dyn Error>> {
    let display = Box::new(event_loop.owned_display_handle());
    let mut descriptor = wgpu::InstanceDescriptor::new_with_display_handle_from_env(display);
    descriptor.backends &= backends;
    let instance = wgpu::Instance::new(descriptor);
    let surface = instance.create_surface(window.clone())?;
    let size = window.inner_size();
    Ok(Renderer::new(instance, surface, (size.width, size.height))?)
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
}

impl App {
    fn open(&self, event_loop: &ActiveEventLoop) -> Result<View, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title("DimaSter")
            // адаптер доступности нужно создать до первого показа окна
            .with_visible(false)
            .with_window_icon(window_icon())
            .with_decorations(self.config.window.frame() == Decorations::System)
            .with_transparent(true)
            .with_blur(self.config.window.blur)
            // app_id нужен правилам окон композитора
            .with_name(class(), "dimaster");
        let window = Arc::new(event_loop.create_window(attributes)?);
        let adapter = Adapter::with_event_loop_proxy(event_loop, &window, self.proxy.clone());
        window.set_visible(true);
        window.set_ime_allowed(true);
        let config = self.config.clone();
        let renderer = chosen_renderer(&config, event_loop, &window)?;
        let fonts = settings::fonts(&config, window.scale_factor())?;
        let proxy = self.proxy.clone();
        let wake = move || drop(proxy.send_event(Wake::Output));
        // окну со своим классом размер задаёт правило композитора
        if CLASS.get().is_none() {
            request_size(&window, &config, &fonts);
        }
        let mut view = View::new(window, renderer, fonts, config, &self.args, wake);
        view.access = Some(Access::new(adapter));
        Ok(view)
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
            Wake::Access(event) => view.access_event(&event),
            Wake::SpawnDone { id, result } => view.on_spawn_done(id, result),
            // shell завершился сам — восстанавливать нечего
            Wake::Output if !view.on_output() => {
                view.close_session(false);
                event_loop.exit();
            }
            Wake::Output => {}
        }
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
    }
}

fn window_icon() -> Option<Icon> {
    let png = dimaster_image::decode_png(include_bytes!("../../../../assets/dimaster.png"))?;
    Icon::from_rgba(png.pixels, png.width as u32, png.height as u32).ok()
}

// каждый обработчик начинает с захвата терминала
fn locked(view: &mut Option<View>) -> Option<&mut View> {
    let view = view.as_mut()?;
    view.term.acquire();
    Some(view)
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

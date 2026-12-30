#![allow(dead_code)]
//! Нативный бэкенд macOS на базе AppKit (`objc2`, `objc2-app-kit`, `objc2-foundation`).
//!
//! Предоставляет тот же крейт-внутренний интерфейс, что и `platform/linux`,
//! чтобы `app/` работал без условной компиляции под конкретную ОС.

pub(crate) mod events;
pub(crate) mod keyboard;
mod menu;
mod window;

use std::collections::VecDeque;
use std::ffi::c_int;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEventMask, NSEventType};
use objc2_foundation::{MainThreadMarker, NSDate, NSDefaultRunLoopMode};
use raw_window_handle::{
    AppKitDisplayHandle, DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle,
    RawDisplayHandle, RawWindowHandle, WindowHandle,
};

use crate::platform::types::{
    ControlFlow, CursorIcon, ElementState, Fullscreen, PhysicalPosition, PhysicalSize,
    ResizeDirection, UserAttentionType, WindowEvent, WindowId,
};
use crate::platform::wake::{WakePipe, wake_raw_fd};
use events::{
    close_requested_event, cursor_moved_event, mouse_input_event, translate_scroll_delta,
};
use keyboard::{MacosKeyConfig, RawMacosKeyEvent, translate_key_event, translate_modifiers};
use window::{MacosWindow, MacosWindowSpec};

/// Настройки создаваемого окна на macOS.
#[derive(Debug, Clone)]
pub(crate) struct WindowAttributes {
    /// Заголовок окна.
    pub(crate) title: String,
    /// Идентификатор приложения.
    pub(crate) app_id: String,
    /// Начальная ширина окна в логических точках (pt).
    pub(crate) width: u32,
    /// Начальная высота окна в логических точках (pt).
    pub(crate) height: u32,
    /// Показывать ли системную строку заголовка.
    pub(crate) decorations: bool,
    /// Прозрачный фон окна.
    pub(crate) transparent: bool,
    /// Системное размытие (`NSVisualEffectView`).
    pub(crate) blur: bool,
    /// Показывать ли окно сразу после создания.
    pub(crate) visible: bool,
}

impl Default for WindowAttributes {
    fn default() -> Self {
        Self {
            title: "DimaSter".to_owned(),
            app_id: "dimaster".to_owned(),
            width: 1000,
            height: 700,
            decorations: true,
            transparent: false,
            blur: false,
            visible: true,
        }
    }
}

impl WindowAttributes {
    /// Задаёт заголовок окна.
    pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Задаёт начальную видимость окна.
    pub(crate) fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Включает или выключает прозрачность окна.
    pub(crate) fn with_transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self
    }

    /// Включает или выключает системную рамку окна.
    pub(crate) fn with_decorations(mut self, decorations: bool) -> Self {
        self.decorations = decorations;
        self
    }

    /// Включает или выключает эффект vibrancy (`NSVisualEffectView`).
    pub(crate) fn with_blur(mut self, blur: bool) -> Self {
        self.blur = blur;
        self
    }

    /// Задаёт начальный размер клиентской области.
    pub(crate) fn with_inner_size(mut self, size: PhysicalSize<u32>) -> Self {
        self.width = size.width;
        self.height = size.height;
        self
    }

    /// Задаёт идентификатор приложения.
    pub(crate) fn with_name(
        mut self,
        app_id: impl Into<String>,
        _instance: impl Into<String>,
    ) -> Self {
        self.app_id = app_id.into();
        self
    }

    /// Заглушка для совместимости с API иконки Linux.
    pub(crate) fn with_window_icon(self, _icon: Option<()>) -> Self {
        self
    }
}

/// Нативное окно macOS.
pub(crate) struct Window {
    inner: Mutex<MacosWindow>,
    redraw_pending: AtomicBool,
    wake_wr: c_int,
    display_raw: RawDisplayHandle,
    window_raw: RawWindowHandle,
}

// SAFETY: `RawDisplayHandle`/`RawWindowHandle` указывают на объекты внутри `inner`.
unsafe impl Send for Window {}
unsafe impl Sync for Window {}

impl Window {
    fn create(attrs: WindowAttributes, wake_wr: c_int) -> Result<Self, String> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| "Окно macOS должно создаваться в главном потоке".to_owned())?;
        let spec = MacosWindowSpec {
            title: &attrs.title,
            width: attrs.width as f64,
            height: attrs.height as f64,
            decorations: attrs.decorations,
            transparent: attrs.transparent,
            blur: attrs.blur,
            visible: attrs.visible,
        };
        let macos_win = MacosWindow::new(mtm, spec)?;
        let display_raw = macos_win.raw_display_handle();
        let window_raw = macos_win.raw_window_handle()?;
        Ok(Self {
            inner: Mutex::new(macos_win),
            redraw_pending: AtomicBool::new(true),
            wake_wr,
            display_raw,
            window_raw,
        })
    }

    fn lock_inner(&self) -> std::sync::MutexGuard<'_, MacosWindow> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Возвращает идентификатор окна.
    pub(crate) fn id(&self) -> WindowId {
        WindowId(1)
    }

    /// Возвращает настройки окна по умолчанию.
    pub(crate) fn default_attributes() -> WindowAttributes {
        WindowAttributes::default()
    }

    /// Возвращает текущий физический размер клиентской области.
    pub(crate) fn inner_size(&self) -> PhysicalSize<u32> {
        self.lock_inner().inner_size()
    }

    /// Возвращает коэффициент масштабирования Retina.
    pub(crate) fn scale_factor(&self) -> f64 {
        self.lock_inner().scale_factor()
    }

    /// Запрашивает перерисовку окна и будит цикл событий.
    pub(crate) fn request_redraw(&self) {
        self.redraw_pending.store(true, Ordering::Release);
        self.lock_inner().request_redraw();
        wake_raw_fd(self.wake_wr);
    }

    /// Устанавливает заголовок окна.
    pub(crate) fn set_title(&self, title: &str) {
        self.lock_inner().set_title(title);
    }

    /// Показывает или скрывает окно.
    pub(crate) fn set_visible(&self, visible: bool) {
        self.lock_inner().set_visible(visible);
    }

    /// Включает или выключает системную рамку окна.
    pub(crate) fn set_decorations(&self, decorations: bool) {
        self.lock_inner().set_decorations(decorations);
    }

    /// Включает или выключает системное размытие (`NSVisualEffectView`).
    pub(crate) fn set_blur(&self, blur: bool) {
        self.lock_inner().set_blur(blur);
    }

    /// Разрешает или запрещает ввод IME.
    pub(crate) fn set_ime_allowed(&self, allowed: bool) {
        self.lock_inner().set_ime_allowed(allowed);
    }

    /// Передаёт позицию курсора для окна кандидатов IME.
    pub(crate) fn set_ime_cursor_area(
        &self,
        position: PhysicalPosition<u32>,
        size: PhysicalSize<u32>,
    ) {
        self.lock_inner().set_ime_cursor_area(position, size);
    }

    /// Меняет форму указателя мыши.
    pub(crate) fn set_cursor(&self, icon: CursorIcon) {
        self.lock_inner().set_cursor(icon);
    }

    /// Показывает или скрывает курсор мыши.
    pub(crate) fn set_cursor_visible(&self, visible: bool) {
        self.lock_inner().set_cursor_visible(visible);
    }

    /// Сворачивает или восстанавливает окно.
    pub(crate) fn set_minimized(&self, minimized: bool) {
        self.lock_inner().set_minimized(minimized);
    }

    /// Проверяет, развёрнуто ли окно.
    pub(crate) fn is_maximized(&self) -> bool {
        self.lock_inner().is_maximized()
    }

    /// Разворачивает или восстанавливает окно.
    pub(crate) fn set_maximized(&self, maximized: bool) {
        self.lock_inner().set_maximized(maximized);
    }

    /// Возвращает текущий полноэкранный режим, если он активен.
    pub(crate) fn fullscreen(&self) -> Option<Fullscreen> {
        self.lock_inner().fullscreen()
    }

    /// Включает или выключает полноэкранный режим.
    pub(crate) fn set_fullscreen(&self, fs: Option<Fullscreen>) {
        self.lock_inner().set_fullscreen(fs);
    }

    /// Запрашивает внимание пользователя через иконку в Dock.
    pub(crate) fn request_user_attention(&self, kind: Option<UserAttentionType>) {
        self.lock_inner().request_user_attention(kind);
    }

    /// Перетаскивание окна обрабатывается системным заголовком AppKit.
    pub(crate) fn drag_window(&self) -> Result<(), ()> {
        self.lock_inner().drag_window()
    }

    /// Изменение размера окна обрабатывается системой macOS.
    pub(crate) fn drag_resize_window(&self, dir: ResizeDirection) -> Result<(), ()> {
        self.lock_inner().drag_resize_window(dir)
    }

    /// Запрашивает новый физический размер клиентской области.
    pub(crate) fn request_inner_size(&self, size: PhysicalSize<u32>) -> Option<PhysicalSize<u32>> {
        self.lock_inner().request_inner_size(size)
    }
}

impl std::fmt::Debug for Window {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Window").finish()
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: `AppKitDisplayHandle` не хранит сырых указателей.
        Ok(unsafe { DisplayHandle::borrow_raw(self.display_raw) })
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: `window_raw` указывает на `NSView` внутри `Window`.
        Ok(unsafe { WindowHandle::borrow_raw(self.window_raw) })
    }
}

/// Владеющая обёртка над `RawDisplayHandle::AppKit`.
#[derive(Clone, Copy)]
pub(crate) struct OwnedDisplayHandle {
    raw: RawDisplayHandle,
}

unsafe impl Send for OwnedDisplayHandle {}
unsafe impl Sync for OwnedDisplayHandle {}

impl std::fmt::Debug for OwnedDisplayHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwnedDisplayHandle").finish()
    }
}

impl HasDisplayHandle for OwnedDisplayHandle {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: `AppKitDisplayHandle` не хранит сырых указателей.
        Ok(unsafe { DisplayHandle::borrow_raw(self.raw) })
    }
}

/// Прокси для пробуждения цикла событий из фоновых потоков.
pub(crate) struct EventLoopProxy<T> {
    queue: Arc<Mutex<VecDeque<T>>>,
    wake_wr: c_int,
}

impl<T> Clone for EventLoopProxy<T> {
    fn clone(&self) -> Self {
        Self {
            queue: self.queue.clone(),
            wake_wr: self.wake_wr,
        }
    }
}

impl<T> EventLoopProxy<T> {
    /// Кладёт пользовательское событие в очередь и будит цикл событий.
    pub(crate) fn send_event(&self, event: T) -> Result<(), ()> {
        let mut guard = self
            .queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.push_back(event);
        drop(guard);
        wake_raw_fd(self.wake_wr);
        Ok(())
    }
}

/// Активный контекст цикла событий AppKit.
pub(crate) struct ActiveEventLoop {
    wake_wr: c_int,
    window: Mutex<Option<Arc<Window>>>,
    control_flow: Mutex<ControlFlow>,
    exiting: AtomicBool,
}

impl ActiveEventLoop {
    /// Создаёт и регистрирует главное окно.
    pub(crate) fn create_window(&self, attrs: WindowAttributes) -> Result<Arc<Window>, String> {
        let win = Arc::new(Window::create(attrs, self.wake_wr)?);
        let mut guard = self
            .window
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = Some(win.clone());
        Ok(win)
    }

    /// Возвращает дескриптор дисплея AppKit.
    pub(crate) fn owned_display_handle(&self) -> OwnedDisplayHandle {
        OwnedDisplayHandle {
            raw: RawDisplayHandle::AppKit(AppKitDisplayHandle::new()),
        }
    }

    /// Задаёт политику ожидания цикла событий.
    pub(crate) fn set_control_flow(&self, cf: ControlFlow) {
        let mut guard = self
            .control_flow
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = cf;
    }

    /// Завершает цикл событий.
    pub(crate) fn exit(&self) {
        self.exiting.store(true, Ordering::Release);
        wake_raw_fd(self.wake_wr);
    }
}

/// Обработчик событий приложения.
pub(crate) trait ApplicationHandler<T: 'static> {
    /// Вызывается при старте цикла событий, когда можно создавать окно.
    fn resumed(&mut self, event_loop: &ActiveEventLoop);
    /// Вызывается для каждого события из фоновых потоков.
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: T);
    /// Вызывается для каждого события окна.
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent);
    /// Вызывается перед переходом в ожидание.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop);
}

/// Главный цикл событий macOS поверх `NSApplication`.
pub(crate) struct EventLoop<T> {
    wake: Option<WakePipe>,
    queue: Arc<Mutex<VecDeque<T>>>,
}

impl<T: 'static> EventLoop<T> {
    /// Создаёт билдер цикла событий с пользовательскими сообщениями.
    pub(crate) fn with_user_event() -> Self {
        Self {
            wake: None,
            queue: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    /// Инициализирует канал пробуждения.
    pub(crate) fn build(self) -> Result<Self, io::Error> {
        Ok(Self {
            wake: Some(WakePipe::new()?),
            queue: self.queue,
        })
    }

    /// Создаёт клонируемый прокси для отправки событий из других потоков.
    pub(crate) fn create_proxy(&self) -> EventLoopProxy<T> {
        let wake_wr = self.wake.as_ref().map_or(-1, WakePipe::write_fd);
        EventLoopProxy {
            queue: self.queue.clone(),
            wake_wr,
        }
    }

    /// Запускает цикл событий AppKit до вызова `event_loop.exit()`.
    pub(crate) fn run_app<A: ApplicationHandler<T>>(self, app: &mut A) -> Result<(), io::Error> {
        let mtm = MainThreadMarker::new().ok_or_else(|| {
            io::Error::new(io::ErrorKind::Unsupported, "требуется главный поток macOS")
        })?;
        let wake = match self.wake {
            Some(pipe) => pipe,
            None => WakePipe::new()?,
        };
        init_ns_application(mtm);
        let active = ActiveEventLoop {
            wake_wr: wake.write_fd(),
            window: Mutex::new(None),
            control_flow: Mutex::new(ControlFlow::Wait),
            exiting: AtomicBool::new(false),
        };
        app.resumed(&active);
        pump_loop(mtm, &self.queue, &active, &wake, app);
        Ok(())
    }
}

fn init_ns_application(mtm: MainThreadMarker) {
    let ns_app = NSApplication::sharedApplication(mtm);
    ns_app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    menu::install_main_menu(mtm);
    ns_app.finishLaunching();
}

fn pump_loop<T: 'static, A: ApplicationHandler<T>>(
    mtm: MainThreadMarker,
    queue: &Mutex<VecDeque<T>>,
    active: &ActiveEventLoop,
    wake: &WakePipe,
    app: &mut A,
) {
    let ns_app = NSApplication::sharedApplication(mtm);
    while !active.exiting.load(Ordering::Acquire) {
        dispatch_user_events(queue, active, app);
        pump_ns_events(&ns_app, active, app);
        emit_pending_redraw(active, app);
        app.about_to_wait(active);
        if !active.exiting.load(Ordering::Acquire) {
            wake.drain();
        }
    }
}

fn dispatch_user_events<T: 'static, A: ApplicationHandler<T>>(
    queue: &Mutex<VecDeque<T>>,
    active: &ActiveEventLoop,
    app: &mut A,
) {
    while !active.exiting.load(Ordering::Acquire) {
        let event = queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop_front();
        let Some(event) = event else {
            break;
        };
        app.user_event(active, event);
    }
}

fn pump_ns_events<T: 'static, A: ApplicationHandler<T>>(
    ns_app: &NSApplication,
    active: &ActiveEventLoop,
    app: &mut A,
) {
    let until = next_deadline(active);
    let mode = unsafe { NSDefaultRunLoopMode };
    let first = ns_app.nextEventMatchingMask_untilDate_inMode_dequeue(
        NSEventMask::Any,
        Some(&until),
        mode,
        true,
    );
    if let Some(ev) = first {
        forward_ns_event(ns_app, &ev, active, app);
    }
}

fn next_deadline(active: &ActiveEventLoop) -> objc2::rc::Retained<NSDate> {
    let flow = *active
        .control_flow
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match flow {
        ControlFlow::Poll => NSDate::distantPast(),
        ControlFlow::Wait => NSDate::dateWithTimeIntervalSinceNow(0.05),
        ControlFlow::WaitUntil(at) => {
            let secs = at
                .saturating_duration_since(std::time::Instant::now())
                .as_secs_f64();
            NSDate::dateWithTimeIntervalSinceNow(secs)
        }
    }
}

fn emit_pending_redraw<T: 'static, A: ApplicationHandler<T>>(
    active: &ActiveEventLoop,
    app: &mut A,
) {
    let window = active
        .window
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let Some(win) = window else { return };
    if win.redraw_pending.swap(false, Ordering::AcqRel) {
        app.window_event(active, WindowId(1), WindowEvent::RedrawRequested);
    }
}

fn forward_ns_event<T: 'static, A: ApplicationHandler<T>>(
    ns_app: &NSApplication,
    ev: &objc2_app_kit::NSEvent,
    active: &ActiveEventLoop,
    app: &mut A,
) {
    let scale = active
        .window
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .map_or(1.0, |w| w.scale_factor());
    if let Some(win_ev) = translate_ns_event(ev, scale) {
        app.window_event(active, WindowId(1), win_ev);
    }
    ns_app.sendEvent(ev);
}

fn translate_ns_event(ev: &objc2_app_kit::NSEvent, scale: f64) -> Option<WindowEvent> {
    let kind = ev.r#type();
    match kind {
        NSEventType::KeyDown | NSEventType::KeyUp => Some(WindowEvent::KeyboardInput {
            event: translate_key_event(&raw_key_from_ns(ev, kind == NSEventType::KeyDown)),
        }),
        NSEventType::FlagsChanged => Some(WindowEvent::ModifiersChanged(translate_modifiers(
            ev.modifierFlags().bits() as u64,
            MacosKeyConfig::default(),
            matches!(ev.keyCode(), 0x3D),
        ))),
        NSEventType::ApplicationDefined => Some(close_requested_event()),
        _ => translate_ns_pointer_event(ev, kind, scale),
    }
}

fn translate_ns_pointer_event(
    ev: &objc2_app_kit::NSEvent,
    kind: NSEventType,
    scale: f64,
) -> Option<WindowEvent> {
    match kind {
        NSEventType::LeftMouseDown | NSEventType::RightMouseDown | NSEventType::OtherMouseDown => {
            Some(mouse_input_event(true, ev.buttonNumber()))
        }
        NSEventType::LeftMouseUp | NSEventType::RightMouseUp | NSEventType::OtherMouseUp => {
            Some(mouse_input_event(false, ev.buttonNumber()))
        }
        NSEventType::MouseMoved
        | NSEventType::LeftMouseDragged
        | NSEventType::RightMouseDragged => {
            let loc = ev.locationInWindow();
            Some(cursor_moved_event(loc.x, loc.y, 0.0, scale))
        }
        NSEventType::ScrollWheel => Some(WindowEvent::MouseWheel {
            delta: translate_scroll_delta(
                ev.scrollingDeltaX(),
                ev.scrollingDeltaY(),
                ev.hasPreciseScrollingDeltas(),
                scale,
            ),
        }),
        _ => None,
    }
}

fn raw_key_from_ns(ev: &objc2_app_kit::NSEvent, pressed: bool) -> RawMacosKeyEvent {
    let chars = ev.characters().map(|s| s.to_string());
    let chars_no_mod = ev.charactersIgnoringModifiers().map(|s| s.to_string());
    RawMacosKeyEvent {
        key_code: ev.keyCode(),
        modifier_flags: ev.modifierFlags().bits() as u64,
        characters: chars,
        characters_ignoring_modifiers: chars_no_mod,
        state: if pressed {
            ElementState::Pressed
        } else {
            ElementState::Released
        },
        repeat: pressed && ev.isARepeat(),
    }
}

#![allow(dead_code)]
//! Нативная оконная обвязка Linux (Wayland `xdg-shell` + X11 `libX11` + `libxkbcommon`).
//!
//! Заменяет сторонний крейт `winit` и его транзитивные зависимости (`wayland-client`,
//! `wayland-backend`, `sctk-adwaita`, `tiny-skia`, `x11rb`).

pub(crate) mod types;
mod wayland;
mod wayland_scale;
mod x11;
mod xkb;

use std::collections::VecDeque;
use std::ffi::{c_int, c_ulong, c_void};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle, WindowHandle, XlibDisplayHandle,
    XlibWindowHandle,
};

pub(crate) use types::*;
use wayland::WaylandWindow;
use x11::X11Window;

/// Настройки создаваемого окна.
#[derive(Debug, Clone)]
pub(crate) struct WindowAttributes {
    pub(crate) title: String,
    pub(crate) app_id: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) decorations: bool,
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
            visible: true,
        }
    }
}

impl WindowAttributes {
    pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub(crate) fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub(crate) fn with_transparent(self, _transparent: bool) -> Self {
        self
    }

    pub(crate) fn with_decorations(mut self, decorations: bool) -> Self {
        self.decorations = decorations;
        self
    }

    pub(crate) fn with_blur(self, _blur: bool) -> Self {
        self
    }

    pub(crate) fn with_inner_size(mut self, size: PhysicalSize<u32>) -> Self {
        self.width = size.width;
        self.height = size.height;
        self
    }

    pub(crate) fn with_name(
        mut self,
        app_id: impl Into<String>,
        _instance: impl Into<String>,
    ) -> Self {
        self.app_id = app_id.into();
        self
    }

    pub(crate) fn with_window_icon(self, _icon: Option<()>) -> Self {
        self
    }
}

enum Backend {
    Wayland(WaylandWindow),
    X11(X11Window),
}

/// Нативное окно (Wayland или X11).
pub(crate) struct Window {
    backend: Mutex<Backend>,
    redraw_pending: AtomicBool,
    wake_wr: c_int,
    display_raw: RawDisplayHandle,
    window_raw: RawWindowHandle,
}

// SAFETY: `RawDisplayHandle`/`RawWindowHandle` указывают на объекты внутри `backend` и живут не дольше `Window`.
unsafe impl Send for Window {}
unsafe impl Sync for Window {}

impl Window {
    fn create(attrs: WindowAttributes, wake_wr: c_int) -> Result<Self, String> {
        let force_x11 = std::env::var("WINIT_UNIX_BACKEND").ok().as_deref() == Some("x11")
            || std::env::var("DIMASTER_BACKEND").ok().as_deref() == Some("x11");
        let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        if !force_x11 && has_wayland {
            if let Ok(wl) = WaylandWindow::new(
                &attrs.title,
                &attrs.app_id,
                attrs.width,
                attrs.height,
                attrs.decorations,
            ) {
                let d = WaylandDisplayHandle::new(NonNull::new(wl.display).unwrap());
                let w = WaylandWindowHandle::new(NonNull::new(wl.surface).unwrap());
                return Ok(Self {
                    backend: Mutex::new(Backend::Wayland(wl)),
                    redraw_pending: AtomicBool::new(true),
                    wake_wr,
                    display_raw: RawDisplayHandle::Wayland(d),
                    window_raw: RawWindowHandle::Wayland(w),
                });
            }
        }
        let x11 = X11Window::new(
            &attrs.title,
            &attrs.app_id,
            attrs.width,
            attrs.height,
            attrs.decorations,
        )?;
        if attrs.visible {
            x11.set_visible(true);
        }
        let d = XlibDisplayHandle::new(NonNull::new(x11.display_ptr()), 0);
        let w = XlibWindowHandle::new(x11.window as c_ulong);
        Ok(Self {
            backend: Mutex::new(Backend::X11(x11)),
            redraw_pending: AtomicBool::new(true),
            wake_wr,
            display_raw: RawDisplayHandle::Xlib(d),
            window_raw: RawWindowHandle::Xlib(w),
        })
    }

    pub(crate) fn id(&self) -> WindowId {
        WindowId(1)
    }

    pub(crate) fn default_attributes() -> WindowAttributes {
        WindowAttributes::default()
    }

    pub(crate) fn inner_size(&self) -> PhysicalSize<u32> {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.inner_size(),
            Backend::X11(x) => x.inner_size(),
        }
    }

    pub(crate) fn scale_factor(&self) -> f64 {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.scale_factor(),
            Backend::X11(x) => x.scale_factor(),
        }
    }

    pub(crate) fn request_redraw(&self) {
        self.redraw_pending.store(true, Ordering::Release);
        wake_pipe(self.wake_wr);
    }

    pub(crate) fn set_title(&self, title: &str) {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.set_title(title),
            Backend::X11(x) => x.set_title(title),
        }
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        if let Backend::X11(x) = &*self.backend.lock().unwrap() {
            x.set_visible(visible);
        }
    }

    pub(crate) fn set_decorations(&self, decorations: bool) {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.set_decorations(decorations),
            Backend::X11(x) => x.set_decorations(decorations),
        }
    }

    pub(crate) fn set_blur(&self, _blur: bool) {}

    pub(crate) fn set_ime_allowed(&self, _allowed: bool) {}

    pub(crate) fn set_ime_cursor_area(
        &self,
        _position: PhysicalPosition<u32>,
        _size: PhysicalSize<u32>,
    ) {
    }

    pub(crate) fn set_cursor(&self, icon: CursorIcon) {
        if let Backend::X11(x) = &mut *self.backend.lock().unwrap() {
            x.set_cursor(icon);
        }
    }

    pub(crate) fn set_cursor_visible(&self, visible: bool) {
        if let Backend::X11(x) = &mut *self.backend.lock().unwrap() {
            x.set_cursor_visible(visible);
        }
    }

    pub(crate) fn set_minimized(&self, minimized: bool) {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) if minimized => w.set_minimized(),
            Backend::X11(x) => x.set_minimized(minimized),
            _ => {}
        }
    }

    pub(crate) fn is_maximized(&self) -> bool {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.is_maximized(),
            Backend::X11(x) => x.is_maximized(),
        }
    }

    pub(crate) fn set_maximized(&self, maximized: bool) {
        match &mut *self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.set_maximized(maximized),
            Backend::X11(x) => x.set_maximized(maximized),
        }
    }

    pub(crate) fn fullscreen(&self) -> Option<Fullscreen> {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.fullscreen(),
            Backend::X11(x) => x.fullscreen(),
        }
    }

    pub(crate) fn set_fullscreen(&self, fs: Option<Fullscreen>) {
        match &mut *self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.set_fullscreen(fs),
            Backend::X11(x) => x.set_fullscreen(fs),
        }
    }

    pub(crate) fn request_user_attention(&self, kind: Option<UserAttentionType>) {
        if let Backend::X11(x) = &*self.backend.lock().unwrap() {
            x.request_user_attention(kind);
        }
    }

    pub(crate) fn drag_window(&self) -> Result<(), ()> {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.drag_window(),
            Backend::X11(x) => x.drag_window(),
        }
    }

    pub(crate) fn drag_resize_window(&self, dir: ResizeDirection) -> Result<(), ()> {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.drag_resize_window(dir),
            Backend::X11(x) => x.drag_resize_window(dir),
        }
    }

    pub(crate) fn request_inner_size(&self, size: PhysicalSize<u32>) -> Option<PhysicalSize<u32>> {
        match &mut *self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.request_inner_size(size),
            Backend::X11(x) => x.request_inner_size(size),
        }
    }

    fn fd(&self) -> c_int {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.fd(),
            Backend::X11(x) => x.fd(),
        }
    }

    fn drain_events(&self, out: &mut Vec<WindowEvent>) {
        match &mut *self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.dispatch_and_drain(out),
            Backend::X11(x) => x.drain_events(out),
        }
        if self.redraw_pending.swap(false, Ordering::AcqRel) {
            out.push(WindowEvent::RedrawRequested);
        }
    }

    fn next_repeat_at(&self) -> Option<Instant> {
        match &*self.backend.lock().unwrap() {
            Backend::Wayland(w) => w.next_repeat_at(),
            Backend::X11(_) => None,
        }
    }
}

impl std::fmt::Debug for Window {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Window").finish()
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: `display_raw` указывает на дисплей внутри `Window`.
        Ok(unsafe { DisplayHandle::borrow_raw(self.display_raw) })
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: `window_raw` указывает на окно внутри `Window`.
        Ok(unsafe { WindowHandle::borrow_raw(self.window_raw) })
    }
}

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
        Ok(unsafe { DisplayHandle::borrow_raw(self.raw) })
    }
}

/// Прокси для пробуждения цикла событий из других потоков.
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
    pub(crate) fn send_event(&self, event: T) -> Result<(), ()> {
        self.queue.lock().unwrap().push_back(event);
        wake_pipe(self.wake_wr);
        Ok(())
    }
}

/// Активный контекст цикла событий.
pub(crate) struct ActiveEventLoop {
    wake_wr: c_int,
    window: Mutex<Option<Arc<Window>>>,
    control_flow: Mutex<ControlFlow>,
    exiting: AtomicBool,
}

impl ActiveEventLoop {
    pub(crate) fn create_window(&self, attrs: WindowAttributes) -> Result<Arc<Window>, String> {
        let win = Arc::new(Window::create(attrs, self.wake_wr)?);
        *self.window.lock().unwrap() = Some(win.clone());
        Ok(win)
    }

    pub(crate) fn owned_display_handle(&self) -> OwnedDisplayHandle {
        let guard = self.window.lock().unwrap();
        let raw = guard
            .as_ref()
            .map(|w| w.display_raw)
            .unwrap_or_else(|| RawDisplayHandle::Xlib(XlibDisplayHandle::new(None, 0)));
        OwnedDisplayHandle { raw }
    }

    pub(crate) fn set_control_flow(&self, cf: ControlFlow) {
        *self.control_flow.lock().unwrap() = cf;
    }

    pub(crate) fn exit(&self) {
        self.exiting.store(true, Ordering::Release);
        wake_pipe(self.wake_wr);
    }
}

/// Обработчик событий приложения.
pub(crate) trait ApplicationHandler<T: 'static> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop);
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: T);
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent);
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop);
}

/// Главный цикл событий поверх `libc::poll` и системных fd.
pub(crate) struct EventLoop<T> {
    wake_rd: c_int,
    wake_wr: c_int,
    queue: Arc<Mutex<VecDeque<T>>>,
}

impl<T: 'static> EventLoop<T> {
    pub(crate) fn with_user_event() -> Self {
        Self {
            wake_rd: -1,
            wake_wr: -1,
            queue: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    pub(crate) fn build(self) -> Result<Self, std::io::Error> {
        let mut fds = [0 as c_int; 2];
        // SAFETY: `pipe2` с `O_NONBLOCK | O_CLOEXEC`.
        let rc = unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) };
        if rc != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self {
            wake_rd: fds[0],
            wake_wr: fds[1],
            queue: self.queue.clone(),
        })
    }

    pub(crate) fn create_proxy(&self) -> EventLoopProxy<T> {
        EventLoopProxy {
            queue: self.queue.clone(),
            wake_wr: self.wake_wr,
        }
    }

    pub(crate) fn run_app<A: ApplicationHandler<T>>(
        self,
        app: &mut A,
    ) -> Result<(), std::io::Error> {
        let active = ActiveEventLoop {
            wake_wr: self.wake_wr,
            window: Mutex::new(None),
            control_flow: Mutex::new(ControlFlow::Wait),
            exiting: AtomicBool::new(false),
        };
        app.resumed(&active);
        let mut events = Vec::new();
        while !active.exiting.load(Ordering::Acquire) {
            while let Some(ev) = {
                let mut q = self.queue.lock().unwrap();
                q.pop_front()
            } {
                app.user_event(&active, ev);
                if active.exiting.load(Ordering::Acquire) {
                    break;
                }
            }
            if active.exiting.load(Ordering::Acquire) {
                break;
            }
            let win_opt = active.window.lock().unwrap().clone();
            if let Some(win) = win_opt.as_ref() {
                win.drain_events(&mut events);
                for ev in events.drain(..) {
                    app.window_event(&active, WindowId(1), ev);
                    if active.exiting.load(Ordering::Acquire) {
                        break;
                    }
                }
            }
            if active.exiting.load(Ordering::Acquire) {
                break;
            }
            app.about_to_wait(&active);
            if active.exiting.load(Ordering::Acquire) {
                break;
            }
            let repeat_at = win_opt.as_ref().and_then(|w| w.next_repeat_at());
            let cf = *active.control_flow.lock().unwrap();
            let mut timeout_ms = match cf {
                ControlFlow::Poll => 0,
                ControlFlow::Wait => -1,
                ControlFlow::WaitUntil(t) => t
                    .saturating_duration_since(Instant::now())
                    .as_millis()
                    .min(i32::MAX as u128) as c_int,
            };
            if let Some(rep) = repeat_at {
                let rep_ms = rep
                    .saturating_duration_since(Instant::now())
                    .as_millis()
                    .min(i32::MAX as u128) as c_int;
                timeout_ms = if timeout_ms < 0 {
                    rep_ms
                } else {
                    timeout_ms.min(rep_ms)
                };
            }
            wait_fds(win_opt.as_deref(), self.wake_rd, timeout_ms);
        }
        Ok(())
    }
}

impl<T> Drop for EventLoop<T> {
    fn drop(&mut self) {
        // SAFETY: закрываем созданные pipe-дескрипторы.
        unsafe {
            if self.wake_rd >= 0 {
                libc::close(self.wake_rd);
            }
            if self.wake_wr >= 0 {
                libc::close(self.wake_wr);
            }
        }
    }
}

fn wake_pipe(fd: c_int) {
    if fd >= 0 {
        let byte = [1u8; 1];
        // SAFETY: неблокирующая запись 1 байта в wake pipe.
        unsafe {
            let _ = libc::write(fd, byte.as_ptr().cast::<c_void>(), 1);
        }
    }
}

fn wait_fds(window: Option<&Window>, wake_rd: c_int, timeout_ms: c_int) {
    let mut prepared_wl = false;
    let disp_fd = if let Some(win) = window {
        let guard = win.backend.lock().unwrap();
        match &*guard {
            Backend::Wayland(w) => {
                w.flush();
                prepared_wl = w.prepare_read();
                w.fd()
            }
            Backend::X11(x) => x.fd(),
        }
    } else {
        -1
    };
    let mut fds = [
        libc::pollfd {
            fd: wake_rd,
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: disp_fd,
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    let nfds = if disp_fd >= 0 { 2 } else { 1 };
    // SAFETY: `fds` валиден, `nfds` <= 2.
    let rc = unsafe { libc::poll(fds.as_mut_ptr(), nfds, timeout_ms) };
    if rc > 0 && fds[0].revents & libc::POLLIN != 0 {
        let mut buf = [0u8; 64];
        // SAFETY: очищаем wake pipe.
        unsafe { while libc::read(wake_rd, buf.as_mut_ptr().cast::<c_void>(), buf.len()) > 0 {} }
    }
    if let Some(win) = window {
        if prepared_wl {
            let guard = win.backend.lock().unwrap();
            if let Backend::Wayland(w) = &*guard {
                if rc > 0 && fds[1].revents & libc::POLLIN != 0 {
                    w.read_events();
                } else {
                    w.cancel_read();
                }
            }
        }
    }
}

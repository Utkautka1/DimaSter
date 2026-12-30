//! Нативный X11-бэкенд окна, событий и ввода (через `libX11` и `libxkbcommon`).

use std::ffi::{CStr, CString, c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::mem::MaybeUninit;
use std::ptr;

use super::xkb::Xkb;
use crate::platform::types::{
    CursorIcon, ElementState, Fullscreen, KeyEvent, ModifiersState, MouseButton, MouseScrollDelta,
    PhysicalPosition, PhysicalSize, ResizeDirection, UserAttentionType, WindowEvent,
};

const KEY_PRESS: c_int = 2;
const KEY_RELEASE: c_int = 3;
const BUTTON_PRESS: c_int = 4;
const BUTTON_RELEASE: c_int = 5;
const MOTION_NOTIFY: c_int = 6;
const LEAVE_NOTIFY: c_int = 8;
const FOCUS_IN: c_int = 9;
const FOCUS_OUT: c_int = 10;
const EXPOSE: c_int = 12;
const CONFIGURE_NOTIFY: c_int = 22;
const CLIENT_MESSAGE: c_int = 33;

const INPUT_OUTPUT: c_uint = 1;
const ALLOC_NONE: c_int = 0;
const TRUE_COLOR: c_int = 4;
const CW_BACK_PIXEL: c_ulong = 1 << 1;
const CW_BORDER_PIXEL: c_ulong = 1 << 3;
const CW_EVENT_MASK: c_ulong = 1 << 11;
const CW_COLORMAP: c_ulong = 1 << 13;

const EVENT_MASK: c_long = (1 << 0)
    | (1 << 1)
    | (1 << 2)
    | (1 << 3)
    | (1 << 5)
    | (1 << 6)
    | (1 << 15)
    | (1 << 17)
    | (1 << 21);

const QUEUED_AFTER_FLUSH: c_int = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct XVisualInfo {
    visual: *mut c_void,
    visualid: c_ulong,
    screen: c_int,
    depth: c_int,
    class: c_int,
    red_mask: c_ulong,
    green_mask: c_ulong,
    blue_mask: c_ulong,
    colormap_size: c_int,
    bits_per_rgb: c_int,
}

#[repr(C)]
struct XSetWindowAttributes {
    background_pixmap: c_ulong,
    background_pixel: c_ulong,
    border_pixmap: c_ulong,
    border_pixel: c_ulong,
    bit_gravity: c_int,
    win_gravity: c_int,
    backing_store: c_int,
    backing_planes: c_ulong,
    backing_pixel: c_ulong,
    save_under: c_int,
    event_mask: c_long,
    do_not_propagate_mask: c_long,
    override_redirect: c_int,
    colormap: c_ulong,
    cursor: c_ulong,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XKeyEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    root: c_ulong,
    subwindow: c_ulong,
    time: c_ulong,
    x: c_int,
    y: c_int,
    x_root: c_int,
    y_root: c_int,
    state: c_uint,
    keycode: c_uint,
    same_screen: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XConfigureEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    event: c_ulong,
    window: c_ulong,
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    border_width: c_int,
    above: c_ulong,
    override_redirect: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XClientMessageEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    message_type: c_ulong,
    format: c_int,
    data: [c_long; 5],
}

#[repr(C)]
#[derive(Clone, Copy)]
union XEvent {
    kind: c_int,
    key: XKeyEvent,
    configure: XConfigureEvent,
    client: XClientMessageEvent,
    pad: [c_long; 24],
}

#[repr(C)]
struct XColor {
    pixel: c_ulong,
    red: u16,
    green: u16,
    blue: u16,
    flags: c_char,
    pad: c_char,
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut c_void;
    fn XCloseDisplay(display: *mut c_void) -> c_int;
    fn XConnectionNumber(display: *mut c_void) -> c_int;
    fn XDefaultScreen(display: *mut c_void) -> c_int;
    fn XRootWindow(display: *mut c_void, screen: c_int) -> c_ulong;
    fn XDefaultVisual(display: *mut c_void, screen: c_int) -> *mut c_void;
    fn XDefaultDepth(display: *mut c_void, screen: c_int) -> c_int;
    fn XDefaultColormap(display: *mut c_void, screen: c_int) -> c_ulong;
    fn XMatchVisualInfo(
        display: *mut c_void,
        screen: c_int,
        depth: c_int,
        class: c_int,
        vinfo: *mut XVisualInfo,
    ) -> c_int;
    fn XCreateColormap(
        display: *mut c_void,
        w: c_ulong,
        visual: *mut c_void,
        alloc: c_int,
    ) -> c_ulong;
    fn XCreateWindow(
        display: *mut c_void,
        parent: c_ulong,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        border_width: c_uint,
        depth: c_int,
        class: c_uint,
        visual: *mut c_void,
        valuemask: c_ulong,
        attributes: *mut XSetWindowAttributes,
    ) -> c_ulong;
    fn XDestroyWindow(display: *mut c_void, w: c_ulong) -> c_int;
    fn XMapWindow(display: *mut c_void, w: c_ulong) -> c_int;
    fn XUnmapWindow(display: *mut c_void, w: c_ulong) -> c_int;
    fn XIconifyWindow(display: *mut c_void, w: c_ulong, screen: c_int) -> c_int;
    fn XResizeWindow(display: *mut c_void, w: c_ulong, width: c_uint, height: c_uint) -> c_int;
    fn XStoreName(display: *mut c_void, w: c_ulong, name: *const c_char) -> c_int;
    fn XInternAtom(display: *mut c_void, name: *const c_char, only_if_exists: c_int) -> c_ulong;
    fn XSetWMProtocols(
        display: *mut c_void,
        w: c_ulong,
        protocols: *mut c_ulong,
        count: c_int,
    ) -> c_int;
    fn XChangeProperty(
        display: *mut c_void,
        w: c_ulong,
        property: c_ulong,
        prop_type: c_ulong,
        format: c_int,
        mode: c_int,
        data: *const u8,
        nelements: c_int,
    ) -> c_int;
    fn XSendEvent(
        display: *mut c_void,
        w: c_ulong,
        propagate: c_int,
        event_mask: c_long,
        event_send: *mut XEvent,
    ) -> c_int;
    fn XEventsQueued(display: *mut c_void, mode: c_int) -> c_int;
    fn XNextEvent(display: *mut c_void, event: *mut XEvent) -> c_int;
    fn XPeekEvent(display: *mut c_void, event: *mut XEvent) -> c_int;
    fn XFlush(display: *mut c_void) -> c_int;
    fn XUngrabPointer(display: *mut c_void, time: c_ulong) -> c_int;
    fn XCreateFontCursor(display: *mut c_void, shape: c_uint) -> c_ulong;
    fn XDefineCursor(display: *mut c_void, w: c_ulong, cursor: c_ulong) -> c_int;
    fn XUndefineCursor(display: *mut c_void, w: c_ulong) -> c_int;
    fn XFreeCursor(display: *mut c_void, cursor: c_ulong) -> c_int;
    fn XCreatePixmap(
        display: *mut c_void,
        d: c_ulong,
        width: c_uint,
        height: c_uint,
        depth: c_uint,
    ) -> c_ulong;
    fn XFreePixmap(display: *mut c_void, pixmap: c_ulong) -> c_int;
    fn XCreatePixmapCursor(
        display: *mut c_void,
        source: c_ulong,
        mask: c_ulong,
        fg: *mut XColor,
        bg: *mut XColor,
        x: c_uint,
        y: c_uint,
    ) -> c_ulong;
    fn XFilterEvent(event: *mut XEvent, w: c_ulong) -> c_int;
    fn XResourceManagerString(display: *mut c_void) -> *const c_char;
    fn XOpenIM(
        display: *mut c_void,
        rdb: *mut c_void,
        res_name: *mut c_char,
        res_class: *mut c_char,
    ) -> *mut c_void;
    fn XCloseIM(im: *mut c_void) -> c_int;
    fn XCreateIC(im: *mut c_void, ...) -> *mut c_void;
    fn XDestroyIC(ic: *mut c_void);
    fn XSetICFocus(ic: *mut c_void);
    fn XUnsetICFocus(ic: *mut c_void);
    fn Xutf8LookupString(
        ic: *mut c_void,
        event: *mut XKeyEvent,
        buffer: *mut c_char,
        bytes: c_int,
        keysym: *mut c_ulong,
        status: *mut c_int,
    ) -> c_int;
}

/// Нативное окно и состояние X11.
struct WindowAtoms {
    wm_delete: c_ulong,
    wm_state: c_ulong,
    maximized_vertical: c_ulong,
    maximized_horizontal: c_ulong,
    fullscreen: c_ulong,
    attention: c_ulong,
    moveresize: c_ulong,
    motif_hints: c_ulong,
    net_wm_name: c_ulong,
    utf8_string: c_ulong,
}

pub(crate) struct X11Window {
    display: *mut c_void,
    screen: c_int,
    root: c_ulong,
    pub(crate) window: c_ulong,
    atoms: WindowAtoms,
    xkb: Xkb,
    xim: *mut c_void,
    xic: *mut c_void,
    size: PhysicalSize<u32>,
    scale: f64,
    last_pointer: PhysicalPosition<f64>,
    last_mods: ModifiersState,
    blank_cursor: c_ulong,
    cur_cursor: c_ulong,
    cursor_hidden: bool,
    maximized: bool,
    fullscreen: Option<Fullscreen>,
}

// SAFETY: X11 окно используется с главного потока; send используется только для wake pipe.
unsafe impl Send for X11Window {}
unsafe impl Sync for X11Window {}

struct NativeWindow {
    screen: c_int,
    root: c_ulong,
    window: c_ulong,
    width: u32,
    height: u32,
    wm_delete: c_ulong,
}

impl WindowAtoms {
    fn load(display: *mut c_void, wm_delete: c_ulong) -> Self {
        Self {
            wm_delete,
            wm_state: unsafe { XInternAtom(display, c"_NET_WM_STATE".as_ptr(), 0) },
            maximized_vertical: unsafe {
                XInternAtom(display, c"_NET_WM_STATE_MAXIMIZED_VERT".as_ptr(), 0)
            },
            maximized_horizontal: unsafe {
                XInternAtom(display, c"_NET_WM_STATE_MAXIMIZED_HORZ".as_ptr(), 0)
            },
            fullscreen: unsafe { XInternAtom(display, c"_NET_WM_STATE_FULLSCREEN".as_ptr(), 0) },
            attention: unsafe {
                XInternAtom(display, c"_NET_WM_STATE_DEMANDS_ATTENTION".as_ptr(), 0)
            },
            moveresize: unsafe { XInternAtom(display, c"_NET_WM_MOVERESIZE".as_ptr(), 0) },
            motif_hints: unsafe { XInternAtom(display, c"_MOTIF_WM_HINTS".as_ptr(), 0) },
            net_wm_name: unsafe { XInternAtom(display, c"_NET_WM_NAME".as_ptr(), 0) },
            utf8_string: unsafe { XInternAtom(display, c"UTF8_STRING".as_ptr(), 0) },
        }
    }
}

fn connect_x11() -> Result<*mut c_void, String> {
    let display = unsafe { XOpenDisplay(ptr::null()) };
    if display.is_null() {
        Err("XOpenDisplay вернул NULL".to_owned())
    } else {
        Ok(display)
    }
}

fn create_native_window(
    display: *mut c_void,
    width: u32,
    height: u32,
) -> Result<NativeWindow, String> {
    let screen = unsafe { XDefaultScreen(display) };
    let root = unsafe { XRootWindow(display, screen) };
    let (window, size) = create_window_id(display, screen, root, width, height)?;
    let wm_delete = unsafe { XInternAtom(display, c"WM_DELETE_WINDOW".as_ptr(), 0) };
    unsafe {
        XSetWMProtocols(display, window, &wm_delete as *const _ as *mut _, 1);
    }
    Ok(NativeWindow {
        screen,
        root,
        window,
        width: size.0,
        height: size.1,
        wm_delete,
    })
}

fn create_window_id(
    display: *mut c_void,
    screen: c_int,
    root: c_ulong,
    width: u32,
    height: u32,
) -> Result<(c_ulong, (u32, u32)), String> {
    let (visual, depth, colormap) = unsafe { pick_visual(display, screen, root) };
    let size = (width.max(100), height.max(100));
    let window = unsafe { create_window_with_attrs(display, root, visual, depth, colormap, size) };
    if window == 0 {
        Err("XCreateWindow не удалось".to_owned())
    } else {
        Ok((window, size))
    }
}

unsafe fn create_window_with_attrs(
    display: *mut c_void,
    root: c_ulong,
    visual: *mut c_void,
    depth: c_int,
    colormap: c_ulong,
    size: (u32, u32),
) -> c_ulong {
    let mut attrs = unsafe { MaybeUninit::<XSetWindowAttributes>::zeroed().assume_init() };
    attrs.background_pixel = 0;
    attrs.border_pixel = 0;
    attrs.colormap = colormap;
    attrs.event_mask = EVENT_MASK;
    unsafe {
        XCreateWindow(
            display,
            root,
            0,
            0,
            size.0,
            size.1,
            0,
            depth,
            INPUT_OUTPUT,
            visual,
            CW_BACK_PIXEL | CW_BORDER_PIXEL | CW_COLORMAP | CW_EVENT_MASK,
            &mut attrs,
        )
    }
}

fn create_input_resources(
    display: *mut c_void,
    window: c_ulong,
) -> (c_ulong, *mut c_void, *mut c_void) {
    let cursor = unsafe { create_blank_cursor(display, window) };
    let xim = unsafe { XOpenIM(display, ptr::null_mut(), ptr::null_mut(), ptr::null_mut()) };
    let xic = if xim.is_null() {
        ptr::null_mut()
    } else {
        unsafe { create_input_context(xim, window) }
    };
    (cursor, xim, xic)
}

unsafe fn create_blank_cursor(display: *mut c_void, window: c_ulong) -> c_ulong {
    let pixmap = unsafe { XCreatePixmap(display, window, 1, 1, 1) };
    let mut color = XColor {
        pixel: 0,
        red: 0,
        green: 0,
        blue: 0,
        flags: 0,
        pad: 0,
    };
    let cursor =
        unsafe { XCreatePixmapCursor(display, pixmap, pixmap, &mut color, &mut color, 0, 0) };
    unsafe {
        XFreePixmap(display, pixmap);
    }
    cursor
}

unsafe fn create_input_context(xim: *mut c_void, window: c_ulong) -> *mut c_void {
    unsafe {
        XCreateIC(
            xim,
            c"inputStyle".as_ptr(),
            0x0408 as c_long,
            c"clientWindow".as_ptr(),
            window,
            c"focusWindow".as_ptr(),
            window,
            ptr::null::<c_void>(),
        )
    }
}

impl X11Window {
    /// Открывает дисплей X11 и создаёт окно с 32-битным ARGB visual при наличии.
    pub(crate) fn new(
        title: &str,
        app_id: &str,
        width: u32,
        height: u32,
        decorations: bool,
    ) -> Result<Self, String> {
        let xkb = Xkb::new_default()
            .ok_or_else(|| "не удалось инициализировать libxkbcommon".to_owned())?;
        let display = connect_x11()?;
        let native = match create_native_window(display, width, height) {
            Ok(native) => native,
            Err(error) => {
                unsafe {
                    XCloseDisplay(display);
                }
                return Err(error);
            }
        };
        let window = create_window_state(display, native, xkb);
        window.set_title(title);
        window.set_identity(app_id);
        window.set_decorations(decorations);
        unsafe {
            XFlush(display);
        }
        Ok(window)
    }

    pub(crate) fn display_ptr(&self) -> *mut c_void {
        self.display
    }

    pub(crate) fn fd(&self) -> c_int {
        // SAFETY: `self.display` валиден.
        unsafe { XConnectionNumber(self.display) }
    }

    pub(crate) fn inner_size(&self) -> PhysicalSize<u32> {
        self.size
    }

    pub(crate) fn scale_factor(&self) -> f64 {
        self.scale
    }

    fn set_identity(&self, app_id: &str) {
        unsafe {
            set_wm_class(self.display, self.window, app_id);
        }
        unsafe {
            set_process_id(self.display, self.window);
        }
    }

    pub(crate) fn set_title(&self, title: &str) {
        if let Ok(c) = CString::new(title) {
            // SAFETY: валидный CString и X11 окно.
            unsafe {
                XStoreName(self.display, self.window, c.as_ptr());
                XChangeProperty(
                    self.display,
                    self.window,
                    self.atoms.net_wm_name,
                    self.atoms.utf8_string,
                    8,
                    0,
                    c.as_bytes().as_ptr(),
                    c.as_bytes().len() as c_int,
                );
                XFlush(self.display);
            }
        }
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        // SAFETY: `self.display` и `self.window` валидны.
        unsafe {
            if visible {
                XMapWindow(self.display, self.window);
            } else {
                XUnmapWindow(self.display, self.window);
            }
            XFlush(self.display);
        }
    }

    pub(crate) fn set_decorations(&self, decorations: bool) {
        let hints: [c_ulong; 5] = [2, 0, u64::from(decorations), 0, 0];
        // SAFETY: `_MOTIF_WM_HINTS` — массив из 5 u64.
        unsafe {
            XChangeProperty(
                self.display,
                self.window,
                self.atoms.motif_hints,
                self.atoms.motif_hints,
                32,
                0,
                hints.as_ptr().cast::<u8>(),
                5,
            );
            XFlush(self.display);
        }
    }

    pub(crate) fn set_cursor(&mut self, icon: CursorIcon) {
        let shape: c_uint = match icon {
            CursorIcon::Default => 68,
            CursorIcon::Text => 152,
            CursorIcon::Pointer => 60,
            CursorIcon::NResize => 138,
            CursorIcon::SResize => 120,
            CursorIcon::EResize => 96,
            CursorIcon::WResize => 144,
            CursorIcon::NeResize => 140,
            CursorIcon::NwResize => 134,
            CursorIcon::SeResize => 14,
            CursorIcon::SwResize => 12,
        };
        // SAFETY: создаём и назначаем стандартный шрифтовой курсор X11.
        unsafe {
            let next = XCreateFontCursor(self.display, shape);
            if !self.cursor_hidden {
                XDefineCursor(self.display, self.window, next);
                XFlush(self.display);
            }
            if self.cur_cursor != 0 {
                XFreeCursor(self.display, self.cur_cursor);
            }
            self.cur_cursor = next;
        }
    }

    pub(crate) fn set_cursor_visible(&mut self, visible: bool) {
        if self.cursor_hidden == !visible {
            return;
        }
        self.cursor_hidden = !visible;
        // SAFETY: переключаем между скрытым 1x1 курсором и активным.
        unsafe {
            if self.cursor_hidden {
                XDefineCursor(self.display, self.window, self.blank_cursor);
            } else if self.cur_cursor != 0 {
                XDefineCursor(self.display, self.window, self.cur_cursor);
            } else {
                XUndefineCursor(self.display, self.window);
            }
            XFlush(self.display);
        }
    }

    pub(crate) fn set_minimized(&self, minimized: bool) {
        if minimized {
            // SAFETY: сворачивает окно через ICCCM.
            unsafe {
                XIconifyWindow(self.display, self.window, self.screen);
                XFlush(self.display);
            }
        }
    }

    pub(crate) fn is_maximized(&self) -> bool {
        self.maximized
    }

    pub(crate) fn set_maximized(&mut self, maximized: bool) {
        self.maximized = maximized;
        self.send_wm_state(
            c_long::from(maximized),
            self.atoms.maximized_vertical,
            self.atoms.maximized_horizontal,
        );
    }

    pub(crate) fn fullscreen(&self) -> Option<Fullscreen> {
        self.fullscreen
    }

    pub(crate) fn set_fullscreen(&mut self, fs: Option<Fullscreen>) {
        self.fullscreen = fs;
        self.send_wm_state(c_long::from(fs.is_some()), self.atoms.fullscreen, 0);
    }

    pub(crate) fn request_user_attention(&self, kind: Option<UserAttentionType>) {
        self.send_wm_state(c_long::from(kind.is_some()), self.atoms.attention, 0);
    }

    pub(crate) fn drag_window(&self) -> Result<(), ()> {
        self.send_moveresize(8); // _NET_WM_MOVERESIZE_MOVE
        Ok(())
    }

    pub(crate) fn drag_resize_window(&self, dir: ResizeDirection) -> Result<(), ()> {
        let code = match dir {
            ResizeDirection::NorthWest => 0,
            ResizeDirection::North => 1,
            ResizeDirection::NorthEast => 2,
            ResizeDirection::East => 3,
            ResizeDirection::SouthEast => 4,
            ResizeDirection::South => 5,
            ResizeDirection::SouthWest => 6,
            ResizeDirection::West => 7,
        };
        self.send_moveresize(code);
        Ok(())
    }

    pub(crate) fn request_inner_size(&self, size: PhysicalSize<u32>) -> Option<PhysicalSize<u32>> {
        // SAFETY: `XResizeWindow` валиден для живого окна.
        unsafe {
            XResizeWindow(
                self.display,
                self.window,
                size.width.max(1),
                size.height.max(1),
            );
            XFlush(self.display);
        }
        None
    }

    fn send_wm_state(&self, action: c_long, prop1: c_ulong, prop2: c_ulong) {
        let mut ev = XEvent {
            client: XClientMessageEvent {
                kind: CLIENT_MESSAGE,
                serial: 0,
                send_event: 1,
                display: self.display,
                window: self.window,
                message_type: self.atoms.wm_state,
                format: 32,
                data: [action, prop1 as c_long, prop2 as c_long, 1, 0],
            },
        };
        // SAFETY: отправляем `_NET_WM_STATE` корневому окну EWMH.
        unsafe {
            XSendEvent(self.display, self.root, 0, (1 << 20) | (1 << 19), &mut ev);
            XFlush(self.display);
        }
    }

    fn send_moveresize(&self, direction: c_long) {
        let mut ev = XEvent {
            client: XClientMessageEvent {
                kind: CLIENT_MESSAGE,
                serial: 0,
                send_event: 1,
                display: self.display,
                window: self.window,
                message_type: self.atoms.moveresize,
                format: 32,
                data: [
                    self.last_pointer.x as c_long,
                    self.last_pointer.y as c_long,
                    direction,
                    1,
                    1,
                ],
            },
        };
        // SAFETY: освобождаем pointer grab и просим WM начать move/resize.
        unsafe {
            XUngrabPointer(self.display, 0);
            XSendEvent(self.display, self.root, 0, (1 << 20) | (1 << 19), &mut ev);
            XFlush(self.display);
        }
    }

    /// Читает все накопившиеся события X11 и переводит их в `WindowEvent`.
    pub(crate) fn drain_events(&mut self, out: &mut Vec<WindowEvent>) {
        // SAFETY: работаем с валидным X11 дисплеем и очередью событий.
        unsafe {
            while XEventsQueued(self.display, QUEUED_AFTER_FLUSH) > 0 {
                let mut ev = MaybeUninit::<XEvent>::zeroed().assume_init();
                XNextEvent(self.display, &mut ev);
                if XFilterEvent(&mut ev, 0) != 0 {
                    continue;
                }
                self.handle_event(&mut ev, out);
            }
        }
    }

    unsafe fn handle_event(&mut self, ev: &mut XEvent, out: &mut Vec<WindowEvent>) {
        unsafe {
            match ev.kind {
                CLIENT_MESSAGE => self.handle_client_message(ev, out),
                CONFIGURE_NOTIFY => self.handle_configure(ev, out),
                EXPOSE => out.push(WindowEvent::RedrawRequested),
                FOCUS_IN => self.handle_focus(true, out),
                FOCUS_OUT => self.handle_focus(false, out),
                KEY_PRESS | KEY_RELEASE => self.handle_key(ev, out),
                BUTTON_PRESS | BUTTON_RELEASE => {
                    self.handle_button(ev.key, ev.kind == BUTTON_PRESS, out)
                }
                MOTION_NOTIFY => self.handle_motion(ev, out),
                LEAVE_NOTIFY => out.push(WindowEvent::CursorLeft),
                _ => {}
            }
        }
    }

    fn handle_client_message(&self, ev: &XEvent, out: &mut Vec<WindowEvent>) {
        if unsafe { ev.client.data[0] } as c_ulong == self.atoms.wm_delete {
            out.push(WindowEvent::CloseRequested);
        }
    }

    fn handle_configure(&mut self, ev: &XEvent, out: &mut Vec<WindowEvent>) {
        let size = unsafe {
            PhysicalSize::new(
                ev.configure.width.max(1) as u32,
                ev.configure.height.max(1) as u32,
            )
        };
        if self.size != size {
            self.size = size;
            out.push(WindowEvent::Resized(size));
        }
    }

    fn handle_focus(&self, focused: bool, out: &mut Vec<WindowEvent>) {
        if !self.xic.is_null() {
            unsafe {
                if focused {
                    XSetICFocus(self.xic);
                } else {
                    XUnsetICFocus(self.xic);
                }
            }
        }
        out.push(WindowEvent::Focused(focused));
    }

    fn handle_motion(&mut self, ev: &XEvent, out: &mut Vec<WindowEvent>) {
        let position = unsafe { PhysicalPosition::new(f64::from(ev.key.x), f64::from(ev.key.y)) };
        self.last_pointer = position;
        out.push(WindowEvent::CursorMoved { position });
    }

    unsafe fn handle_key(&mut self, ev: &mut XEvent, out: &mut Vec<WindowEvent>) {
        let pressed = unsafe { ev.kind == KEY_PRESS };
        let repeat = unsafe { take_key_repeat(self.display, ev, pressed) };
        self.push_modifiers(unsafe { ev.key.state }, out);
        let state = if pressed || repeat {
            ElementState::Pressed
        } else {
            ElementState::Released
        };
        let mut key = self.xkb.key_event(unsafe { ev.key.keycode }, state, repeat);
        if (pressed || repeat) && !self.xic.is_null() {
            unsafe {
                self.lookup_key_text(ev, &mut key);
            }
        }
        out.push(WindowEvent::KeyboardInput { event: key });
    }

    fn push_modifiers(&mut self, state: c_uint, out: &mut Vec<WindowEvent>) {
        let modifiers = self.sync_x11_mods(state);
        if modifiers != self.last_mods {
            self.last_mods = modifiers;
            out.push(WindowEvent::ModifiersChanged(modifiers));
        }
    }

    unsafe fn lookup_key_text(&self, ev: &mut XEvent, key: &mut KeyEvent) {
        let mut buffer = [0u8; 64];
        let (mut symbol, mut status) = (0 as c_ulong, 0);
        let len = unsafe {
            Xutf8LookupString(
                self.xic,
                &mut ev.key,
                buffer.as_mut_ptr().cast(),
                buffer.len() as c_int,
                &mut symbol,
                &mut status,
            )
        };
        if len <= 0 {
            return;
        }
        if let Ok(text) = std::str::from_utf8(&buffer[..len as usize]) {
            if text.is_empty() {
                return;
            }
            key.text = Some(text.to_owned());
            key.text_all_modifiers = Some(text.to_owned());
        }
    }

    fn sync_x11_mods(&mut self, state: c_uint) -> ModifiersState {
        let depressed = state & (1 | 4 | 8 | 64); // Shift | Control | Mod1 | Mod4
        let locked = state & 2; // Lock
        let group = (state >> 13) & 3;
        self.xkb.update_mods(depressed, 0, locked, 0, 0, group)
    }

    fn handle_button(&mut self, ev: XKeyEvent, pressed: bool, out: &mut Vec<WindowEvent>) {
        self.last_pointer = PhysicalPosition::new(f64::from(ev.x), f64::from(ev.y));
        if self.push_scroll_button(ev.keycode, pressed, out) {
            return;
        }
        let button = map_button(ev.keycode);
        let state = if pressed {
            ElementState::Pressed
        } else {
            ElementState::Released
        };
        out.push(WindowEvent::MouseInput { state, button });
    }

    fn push_scroll_button(&self, code: c_uint, pressed: bool, out: &mut Vec<WindowEvent>) -> bool {
        if !pressed || !(4..=7).contains(&code) {
            return false;
        }
        let delta = match code {
            4 => MouseScrollDelta::LineDelta(0.0, 1.0),
            5 => MouseScrollDelta::LineDelta(0.0, -1.0),
            6 => MouseScrollDelta::LineDelta(1.0, 0.0),
            _ => MouseScrollDelta::LineDelta(-1.0, 0.0),
        };
        out.push(WindowEvent::MouseWheel { delta });
        true
    }
}

fn create_window_state(display: *mut c_void, native: NativeWindow, xkb: Xkb) -> X11Window {
    let (blank_cursor, xim, xic) = create_input_resources(display, native.window);
    X11Window {
        display,
        screen: native.screen,
        root: native.root,
        window: native.window,
        atoms: WindowAtoms::load(display, native.wm_delete),
        xkb,
        xim,
        xic,
        size: PhysicalSize::new(native.width, native.height),
        scale: unsafe { read_x11_scale(display) },
        last_pointer: PhysicalPosition::new(0.0, 0.0),
        last_mods: ModifiersState::empty(),
        blank_cursor,
        cur_cursor: 0,
        cursor_hidden: false,
        maximized: false,
        fullscreen: None,
    }
}

unsafe fn take_key_repeat(display: *mut c_void, ev: &mut XEvent, pressed: bool) -> bool {
    if pressed || unsafe { XEventsQueued(display, QUEUED_AFTER_FLUSH) == 0 } {
        return false;
    }
    let mut next = unsafe { MaybeUninit::<XEvent>::zeroed().assume_init() };
    unsafe {
        XPeekEvent(display, &mut next);
    }
    let repeats = unsafe {
        next.kind == KEY_PRESS && next.key.time == ev.key.time && next.key.keycode == ev.key.keycode
    };
    if repeats {
        unsafe {
            XNextEvent(display, &mut next);
        }
    }
    repeats
}

fn map_button(code: c_uint) -> MouseButton {
    match code {
        1 => MouseButton::Left,
        2 => MouseButton::Middle,
        3 => MouseButton::Right,
        8 => MouseButton::Back,
        9 => MouseButton::Forward,
        other => MouseButton::Other(other as u16),
    }
}

unsafe fn set_wm_class(display: *mut c_void, window: c_ulong, app_id: &str) {
    let mut value = Vec::with_capacity(app_id.len() * 2 + 2);
    value.extend_from_slice(app_id.as_bytes());
    value.push(0);
    value.extend_from_slice(app_id.as_bytes());
    value.push(0);
    unsafe {
        XChangeProperty(
            display,
            window,
            67,
            31,
            8,
            0,
            value.as_ptr(),
            value.len() as c_int,
        );
    }
}

unsafe fn set_process_id(display: *mut c_void, window: c_ulong) {
    let atom = unsafe { XInternAtom(display, c"_NET_WM_PID".as_ptr(), 0) };
    let pid = unsafe { libc::getpid() } as c_ulong;
    unsafe {
        XChangeProperty(display, window, atom, 6, 32, 0, (&raw const pid).cast(), 1);
    }
}

impl Drop for X11Window {
    fn drop(&mut self) {
        // SAFETY: освобождаем XIC/XIM, курсоры, окно и дисплей.
        unsafe {
            if !self.xic.is_null() {
                XDestroyIC(self.xic);
            }
            if !self.xim.is_null() {
                XCloseIM(self.xim);
            }
            if self.cur_cursor != 0 {
                XFreeCursor(self.display, self.cur_cursor);
            }
            XFreeCursor(self.display, self.blank_cursor);
            XDestroyWindow(self.display, self.window);
            XCloseDisplay(self.display);
        }
    }
}

unsafe fn pick_visual(
    display: *mut c_void,
    screen: c_int,
    root: c_ulong,
) -> (*mut c_void, c_int, c_ulong) {
    unsafe {
        let mut vinfo = MaybeUninit::<XVisualInfo>::zeroed().assume_init();
        if XMatchVisualInfo(display, screen, 32, TRUE_COLOR, &mut vinfo) != 0 {
            let cmap = XCreateColormap(display, root, vinfo.visual, ALLOC_NONE);
            return (vinfo.visual, vinfo.depth, cmap);
        }
        (
            XDefaultVisual(display, screen),
            XDefaultDepth(display, screen),
            XDefaultColormap(display, screen),
        )
    }
}

fn parse_xft_dpi(resources: &str) -> Option<f64> {
    for line in resources.lines() {
        let Some((key, val)) = line.split_once(':') else {
            continue;
        };
        if key.trim() == "Xft.dpi"
            && let Ok(dpi) = val.trim().parse::<f64>()
            && dpi > 48.0
        {
            return Some((dpi / 96.0).clamp(0.5, 8.0));
        }
    }
    None
}

unsafe fn read_x11_scale(display: *mut c_void) -> f64 {
    if let Ok(gdk) = std::env::var("GDK_SCALE")
        && let Ok(v) = gdk.trim().parse::<f64>()
        && v >= 0.5
    {
        return v.clamp(0.5, 8.0);
    }
    // SAFETY: `XResourceManagerString` возвращает статическую или управляемую Xlib C-строку.
    let raw = unsafe { XResourceManagerString(display) };
    if raw.is_null() {
        return 1.0;
    }
    let text = unsafe { CStr::from_ptr(raw) }.to_string_lossy();
    parse_xft_dpi(&text).unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use super::parse_xft_dpi;

    #[test]
    fn parses_xft_dpi_resources() {
        assert_eq!(
            parse_xft_dpi("Xft.antialias:\t1\nXft.dpi:\t144\n"),
            Some(1.5)
        );
        assert_eq!(parse_xft_dpi("Xcursor.size: 24\n"), None);
    }
}

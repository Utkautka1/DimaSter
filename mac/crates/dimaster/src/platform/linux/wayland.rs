//! Нативный Wayland-бэкенд окна, событий и ввода (`libwayland-client` + `xdg-shell` + `libxkbcommon`).

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;
use std::time::{Duration, Instant};

use super::wayland_scale::{
    DEFAULT_SCALE_120, DecorationListener, FractionalScaleListener, SurfaceListener, SyncTypes,
    WL_SURFACE_SET_BUFFER_SCALE, WP_FRACTIONAL_DESTROY, WP_FRACTIONAL_GET,
    WP_FRACTIONAL_SCALE_INTERFACE, WP_FRACTIONAL_SCALE_MANAGER_INTERFACE, WP_VIEWPORT_DESTROY,
    WP_VIEWPORT_INTERFACE, WP_VIEWPORT_SET_DESTINATION, WP_VIEWPORTER_GET_VIEWPORT,
    WP_VIEWPORTER_INTERFACE, WlInterface, WlMessage, ZXDG_DEC_DESTROY, ZXDG_DEC_MANAGER_GET,
    ZXDG_DEC_SET_MODE, ZXDG_DECORATION_MANAGER_INTERFACE, ZXDG_MODE_CLIENT_SIDE,
    ZXDG_MODE_SERVER_SIDE, ZXDG_TOPLEVEL_DECORATION_INTERFACE, scale_physical_size,
    unscale_dimension,
};
use super::xkb::Xkb;
use crate::platform::types::{
    ElementState, Fullscreen, KeyEvent, ModifiersState, MouseButton, MouseScrollDelta,
    PhysicalPosition, PhysicalSize, ResizeDirection, WindowEvent,
};

const WL_DISPLAY_GET_REGISTRY: u32 = 1;
const WL_REGISTRY_BIND: u32 = 0;
const WL_COMPOSITOR_CREATE_SURFACE: u32 = 0;
const WL_SURFACE_DESTROY: u32 = 0;
const WL_SURFACE_COMMIT: u32 = 6;
const WL_SEAT_GET_POINTER: u32 = 0;
const WL_SEAT_GET_KEYBOARD: u32 = 1;
const WL_MARSHAL_FLAG_DESTROY: u32 = 1 << 0;

const XDG_WM_BASE_GET_XDG_SURFACE: u32 = 2;
const XDG_WM_BASE_PONG: u32 = 3;
const XDG_SURFACE_DESTROY: u32 = 0;
const XDG_SURFACE_GET_TOPLEVEL: u32 = 1;
const XDG_SURFACE_ACK_CONFIGURE: u32 = 4;
const XDG_TOPLEVEL_DESTROY: u32 = 0;
const XDG_TOPLEVEL_SET_TITLE: u32 = 2;
const XDG_TOPLEVEL_SET_APP_ID: u32 = 3;
const XDG_TOPLEVEL_MOVE: u32 = 5;
const XDG_TOPLEVEL_RESIZE: u32 = 6;
const XDG_TOPLEVEL_SET_MAXIMIZED: u32 = 9;
const XDG_TOPLEVEL_UNSET_MAXIMIZED: u32 = 10;
const XDG_TOPLEVEL_SET_FULLSCREEN: u32 = 11;
const XDG_TOPLEVEL_UNSET_FULLSCREEN: u32 = 12;
const XDG_TOPLEVEL_SET_MINIMIZED: u32 = 13;

#[repr(C)]
struct WlArray {
    size: usize,
    alloc: usize,
    data: *mut c_void,
}

#[link(name = "wayland-client")]
unsafe extern "C" {
    static wl_registry_interface: WlInterface;
    static wl_compositor_interface: WlInterface;
    static wl_surface_interface: WlInterface;
    static wl_seat_interface: WlInterface;
    static wl_keyboard_interface: WlInterface;
    static wl_pointer_interface: WlInterface;

    fn wl_display_connect(name: *const c_char) -> *mut c_void;
    fn wl_display_disconnect(display: *mut c_void);
    fn wl_display_get_fd(display: *mut c_void) -> c_int;
    fn wl_display_flush(display: *mut c_void) -> c_int;
    fn wl_display_roundtrip(display: *mut c_void) -> c_int;
    fn wl_display_dispatch_pending(display: *mut c_void) -> c_int;
    fn wl_display_prepare_read(display: *mut c_void) -> c_int;
    fn wl_display_read_events(display: *mut c_void) -> c_int;
    fn wl_display_cancel_read(display: *mut c_void);

    fn wl_proxy_get_version(proxy: *mut c_void) -> u32;
    fn wl_proxy_add_listener(
        proxy: *mut c_void,
        implementation: *const *const c_void,
        data: *mut c_void,
    ) -> c_int;
    fn wl_proxy_marshal_flags(
        proxy: *mut c_void,
        opcode: u32,
        interface: *const WlInterface,
        version: u32,
        flags: u32,
        ...
    ) -> *mut c_void;
    fn wl_proxy_destroy(proxy: *mut c_void);
}

static NULL_TYPES_0: SyncTypes<0> = SyncTypes([]);
static NULL_TYPES_4: SyncTypes<4> = SyncTypes([ptr::null(); 4]);
static NULL_TYPES_5: SyncTypes<5> = SyncTypes([ptr::null(); 5]);
static GET_XDG_SURFACE_TYPES: SyncTypes<2> = SyncTypes([
    &raw const XDG_SURFACE_INTERFACE,
    &raw const wl_surface_interface,
]);
static GET_TOPLEVEL_TYPES: SyncTypes<1> = SyncTypes([&raw const XDG_TOPLEVEL_INTERFACE]);

static XDG_WM_BASE_METHODS: [WlMessage; 4] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_TYPES_0.0.as_ptr(),
    },
    WlMessage {
        name: c"create_positioner".as_ptr(),
        signature: c"n".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"get_xdg_surface".as_ptr(),
        signature: c"no".as_ptr(),
        types: GET_XDG_SURFACE_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"pong".as_ptr(),
        signature: c"u".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
];
static XDG_WM_BASE_EVENTS: [WlMessage; 1] = [WlMessage {
    name: c"ping".as_ptr(),
    signature: c"u".as_ptr(),
    types: NULL_TYPES_4.0.as_ptr(),
}];
static XDG_WM_BASE_INTERFACE: WlInterface = WlInterface {
    name: c"xdg_wm_base".as_ptr(),
    version: 5,
    method_count: 4,
    methods: XDG_WM_BASE_METHODS.as_ptr(),
    event_count: 1,
    events: XDG_WM_BASE_EVENTS.as_ptr(),
};

static XDG_SURFACE_METHODS: [WlMessage; 5] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_TYPES_0.0.as_ptr(),
    },
    WlMessage {
        name: c"get_toplevel".as_ptr(),
        signature: c"n".as_ptr(),
        types: GET_TOPLEVEL_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"get_popup".as_ptr(),
        signature: c"noo".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"set_window_geometry".as_ptr(),
        signature: c"iiii".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"ack_configure".as_ptr(),
        signature: c"u".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
];
static XDG_SURFACE_EVENTS: [WlMessage; 1] = [WlMessage {
    name: c"configure".as_ptr(),
    signature: c"u".as_ptr(),
    types: NULL_TYPES_4.0.as_ptr(),
}];
static XDG_SURFACE_INTERFACE: WlInterface = WlInterface {
    name: c"xdg_surface".as_ptr(),
    version: 5,
    method_count: 5,
    methods: XDG_SURFACE_METHODS.as_ptr(),
    event_count: 1,
    events: XDG_SURFACE_EVENTS.as_ptr(),
};

static XDG_TOPLEVEL_METHODS: [WlMessage; 14] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_TYPES_0.0.as_ptr(),
    },
    WlMessage {
        name: c"set_parent".as_ptr(),
        signature: c"?o".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"set_title".as_ptr(),
        signature: c"s".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"set_app_id".as_ptr(),
        signature: c"s".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"show_window_menu".as_ptr(),
        signature: c"ouii".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"move".as_ptr(),
        signature: c"ou".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"resize".as_ptr(),
        signature: c"ouu".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"set_max_size".as_ptr(),
        signature: c"ii".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"set_min_size".as_ptr(),
        signature: c"ii".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"set_maximized".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_TYPES_0.0.as_ptr(),
    },
    WlMessage {
        name: c"unset_maximized".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_TYPES_0.0.as_ptr(),
    },
    WlMessage {
        name: c"set_fullscreen".as_ptr(),
        signature: c"?o".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"unset_fullscreen".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_TYPES_0.0.as_ptr(),
    },
    WlMessage {
        name: c"set_minimized".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_TYPES_0.0.as_ptr(),
    },
];
static XDG_TOPLEVEL_EVENTS: [WlMessage; 4] = [
    WlMessage {
        name: c"configure".as_ptr(),
        signature: c"iia".as_ptr(),
        types: NULL_TYPES_5.0.as_ptr(),
    },
    WlMessage {
        name: c"close".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_TYPES_0.0.as_ptr(),
    },
    WlMessage {
        name: c"configure_bounds".as_ptr(),
        signature: c"ii".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
    WlMessage {
        name: c"wm_capabilities".as_ptr(),
        signature: c"a".as_ptr(),
        types: NULL_TYPES_4.0.as_ptr(),
    },
];
static XDG_TOPLEVEL_INTERFACE: WlInterface = WlInterface {
    name: c"xdg_toplevel".as_ptr(),
    version: 5,
    method_count: 14,
    methods: XDG_TOPLEVEL_METHODS.as_ptr(),
    event_count: 4,
    events: XDG_TOPLEVEL_EVENTS.as_ptr(),
};

#[repr(C)]
struct RegistryListener {
    global: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *const c_char, u32)>,
    global_remove: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32)>,
}

#[repr(C)]
struct XdgWmBaseListener {
    ping: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32)>,
}

#[repr(C)]
struct XdgSurfaceListener {
    configure: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32)>,
}

#[repr(C)]
struct XdgToplevelListener {
    configure: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, i32, i32, *const WlArray)>,
    close: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    configure_bounds: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, i32, i32)>,
    wm_capabilities: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *const WlArray)>,
}

#[repr(C)]
struct SeatListener {
    capabilities: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32)>,
    name: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char)>,
}

#[repr(C)]
struct KeyboardListener {
    keymap: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, c_int, u32)>,
    enter: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void, *const WlArray)>,
    leave: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void)>,
    key: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, u32, u32)>,
    modifiers: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, u32, u32, u32)>,
    repeat_info: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, i32, i32)>,
}

#[repr(C)]
struct PointerListener {
    enter: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void, i32, i32)>,
    leave: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void)>,
    motion: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, i32, i32)>,
    button: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, u32, u32)>,
    axis: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, i32)>,
    frame: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    axis_source: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32)>,
    axis_stop: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32)>,
    axis_discrete: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32, i32)>,
}

#[derive(Default)]
struct RepeatState {
    rate_hz: i32,
    delay_ms: i32,
    active_key: Option<(u32, Instant)>,
}

struct SharedState {
    compositor: *mut c_void,
    wm_base: *mut c_void,
    seat: *mut c_void,
    keyboard: *mut c_void,
    pointer: *mut c_void,
    surface: *mut c_void,
    viewporter: *mut c_void,
    viewport: *mut c_void,
    fractional_manager: *mut c_void,
    fractional_scale: *mut c_void,
    decoration_manager: *mut c_void,
    decoration: *mut c_void,
    xkb: Xkb,
    last_mods: ModifiersState,
    pointer_serial: u32,
    pointer_pos: PhysicalPosition<f64>,
    scale_120: u32,
    logical_size: PhysicalSize<u32>,
    pending_logical: Option<PhysicalSize<u32>>,
    has_compositor_size: bool,
    size: PhysicalSize<u32>,
    configured: bool,
    maximized: bool,
    fullscreen: Option<Fullscreen>,
    repeat: RepeatState,
    events: Vec<WindowEvent>,
}

macro_rules! initial_shared_state {
    ($xkb:expr, $size:expr) => {
        SharedState {
            compositor: ptr::null_mut(),
            wm_base: ptr::null_mut(),
            seat: ptr::null_mut(),
            keyboard: ptr::null_mut(),
            pointer: ptr::null_mut(),
            surface: ptr::null_mut(),
            viewporter: ptr::null_mut(),
            viewport: ptr::null_mut(),
            fractional_manager: ptr::null_mut(),
            fractional_scale: ptr::null_mut(),
            decoration_manager: ptr::null_mut(),
            decoration: ptr::null_mut(),
            xkb: $xkb,
            last_mods: ModifiersState::empty(),
            pointer_serial: 0,
            pointer_pos: PhysicalPosition::new(0.0, 0.0),
            scale_120: DEFAULT_SCALE_120,
            logical_size: $size,
            pending_logical: None,
            has_compositor_size: false,
            size: $size,
            configured: false,
            maximized: false,
            fullscreen: None,
            repeat: RepeatState {
                rate_hz: 25,
                delay_ms: 400,
                active_key: None,
            },
            events: Vec::new(),
        }
    };
}

impl SharedState {
    fn initial(xkb: Xkb, size: PhysicalSize<u32>) -> Self {
        initial_shared_state!(xkb, size)
    }

    fn scale_factor(&self) -> f64 {
        f64::from(self.scale_120) / f64::from(DEFAULT_SCALE_120)
    }
}

unsafe fn bind_registry(
    registry: *mut c_void,
    name: u32,
    iface_ptr: *const c_char,
    iface: &WlInterface,
    version: u32,
) -> *mut c_void {
    unsafe {
        wl_proxy_marshal_flags(
            registry,
            WL_REGISTRY_BIND,
            iface,
            version,
            0,
            name,
            iface_ptr,
            version,
            ptr::null_mut::<c_void>(),
        )
    }
}

unsafe fn bind_extension(
    st: &mut SharedState,
    registry: *mut c_void,
    name: u32,
    iface: &[u8],
    version: u32,
    _: *mut c_void,
) {
    match iface {
        b"wp_viewporter" if st.viewporter.is_null() => unsafe {
            bind_viewporter(st, registry, name, version)
        },
        b"wp_fractional_scale_manager_v1" if st.fractional_manager.is_null() => unsafe {
            bind_fractional_manager(st, registry, name, version)
        },
        b"zxdg_decoration_manager_v1" if st.decoration_manager.is_null() => unsafe {
            bind_decoration_manager(st, registry, name, version)
        },
        _ => {}
    }
}

unsafe fn bind_viewporter(st: &mut SharedState, registry: *mut c_void, name: u32, version: u32) {
    log::debug!("wayland global: wp_viewporter v{version}");
    st.viewporter = unsafe {
        bind_registry(
            registry,
            name,
            c"wp_viewporter".as_ptr(),
            &WP_VIEWPORTER_INTERFACE,
            version.min(1),
        )
    };
}

unsafe fn bind_fractional_manager(
    st: &mut SharedState,
    registry: *mut c_void,
    name: u32,
    version: u32,
) {
    log::debug!("wayland global: wp_fractional_scale_manager_v1 v{version}");
    st.fractional_manager = unsafe {
        bind_registry(
            registry,
            name,
            c"wp_fractional_scale_manager_v1".as_ptr(),
            &WP_FRACTIONAL_SCALE_MANAGER_INTERFACE,
            version.min(1),
        )
    };
}

unsafe fn bind_decoration_manager(
    st: &mut SharedState,
    registry: *mut c_void,
    name: u32,
    version: u32,
) {
    log::debug!("wayland global: zxdg_decoration_manager_v1 v{version}");
    st.decoration_manager = unsafe {
        bind_registry(
            registry,
            name,
            c"zxdg_decoration_manager_v1".as_ptr(),
            &ZXDG_DECORATION_MANAGER_INTERFACE,
            version.min(2),
        )
    };
}

unsafe extern "C" fn on_registry_global(
    data: *mut c_void,
    registry: *mut c_void,
    name: u32,
    interface: *const c_char,
    version: u32,
) {
    unsafe {
        let state = &mut *data.cast::<SharedState>();
        let iface = CStr::from_ptr(interface).to_bytes();
        if !bind_core_global(state, registry, name, iface, version, data) {
            bind_extension(state, registry, name, iface, version, data);
        }
    }
}

unsafe fn bind_core_global(
    st: &mut SharedState,
    registry: *mut c_void,
    name: u32,
    iface: &[u8],
    version: u32,
    data: *mut c_void,
) -> bool {
    match iface {
        b"wl_compositor" if st.compositor.is_null() => unsafe {
            bind_compositor(st, registry, name, version)
        },
        b"xdg_wm_base" if st.wm_base.is_null() => unsafe {
            bind_wm_base(st, registry, name, version, data)
        },
        b"wl_seat" if st.seat.is_null() => unsafe { bind_seat(st, registry, name, version, data) },
        _ => return false,
    }
    true
}

unsafe fn bind_compositor(st: &mut SharedState, registry: *mut c_void, name: u32, version: u32) {
    st.compositor = unsafe {
        bind_registry(
            registry,
            name,
            c"wl_compositor".as_ptr(),
            &wl_compositor_interface,
            version.min(6),
        )
    };
}

unsafe fn bind_wm_base(
    st: &mut SharedState,
    registry: *mut c_void,
    name: u32,
    version: u32,
    data: *mut c_void,
) {
    st.wm_base = unsafe {
        bind_registry(
            registry,
            name,
            c"xdg_wm_base".as_ptr(),
            &XDG_WM_BASE_INTERFACE,
            version.min(5),
        )
    };
    if !st.wm_base.is_null() {
        unsafe {
            wl_proxy_add_listener(st.wm_base, (&raw const WM_BASE_LISTENER).cast(), data);
        }
    }
}

unsafe fn bind_seat(
    st: &mut SharedState,
    registry: *mut c_void,
    name: u32,
    version: u32,
    data: *mut c_void,
) {
    st.seat = unsafe {
        bind_registry(
            registry,
            name,
            c"wl_seat".as_ptr(),
            &wl_seat_interface,
            version.min(7),
        )
    };
    if !st.seat.is_null() {
        unsafe {
            wl_proxy_add_listener(st.seat, (&raw const SEAT_LISTENER).cast(), data);
        }
    }
}

unsafe extern "C" fn on_registry_remove(_: *mut c_void, _: *mut c_void, _: u32) {}

unsafe extern "C" fn on_wm_ping(_: *mut c_void, wm_base: *mut c_void, serial: u32) {
    unsafe {
        let ver = wl_proxy_get_version(wm_base);
        wl_proxy_marshal_flags(wm_base, XDG_WM_BASE_PONG, ptr::null(), ver, 0, serial);
    }
}

/// Обновляет `wp_viewport.set_destination` или `wl_surface.set_buffer_scale`.
unsafe fn sync_surface_scale(st: &SharedState) {
    if !st.viewport.is_null() {
        unsafe {
            set_viewport_destination(st);
        }
    } else if !st.surface.is_null() {
        unsafe {
            set_surface_scale(st);
        }
    }
}

unsafe fn set_viewport_destination(st: &SharedState) {
    let version = unsafe { wl_proxy_get_version(st.viewport) };
    unsafe {
        wl_proxy_marshal_flags(
            st.viewport,
            WP_VIEWPORT_SET_DESTINATION,
            ptr::null(),
            version,
            0,
            st.logical_size.width as i32,
            st.logical_size.height as i32,
        );
    }
}

unsafe fn set_surface_scale(st: &SharedState) {
    let version = unsafe { wl_proxy_get_version(st.surface) };
    if version < 3 {
        return;
    }
    let scale = ((st.scale_120 + 60) / DEFAULT_SCALE_120).max(1) as i32;
    unsafe {
        wl_proxy_marshal_flags(
            st.surface,
            WL_SURFACE_SET_BUFFER_SCALE,
            ptr::null(),
            version,
            0,
            scale,
        );
    }
}

unsafe fn apply_scale_change(st: &mut SharedState, next_scale_120: u32) {
    if next_scale_120 == 0 || st.scale_120 == next_scale_120 {
        return;
    }
    st.scale_120 = next_scale_120;
    let physical = scale_physical_size(st.logical_size, next_scale_120);
    let changed = st.size != physical;
    st.size = physical;
    if st.configured {
        unsafe {
            emit_scale_change(st, physical, changed);
        }
    }
}

unsafe fn emit_scale_change(st: &mut SharedState, physical: PhysicalSize<u32>, changed: bool) {
    unsafe {
        sync_surface_scale(st);
    }
    st.events.push(WindowEvent::ScaleFactorChanged {
        scale_factor: st.scale_factor(),
    });
    if changed {
        st.events.push(WindowEvent::Resized(physical));
    }
    st.events.push(WindowEvent::RedrawRequested);
}

unsafe extern "C" fn on_fractional_scale(data: *mut c_void, _: *mut c_void, scale_120: u32) {
    log::debug!(
        "wayland fractional preferred_scale={scale_120}/120 ({:.2}x)",
        f64::from(scale_120) / 120.0
    );
    unsafe { apply_scale_change(&mut *data.cast::<SharedState>(), scale_120) };
}

unsafe extern "C" fn on_surface_preferred_scale(data: *mut c_void, _: *mut c_void, factor: i32) {
    log::debug!("wayland surface preferred_buffer_scale={factor}");
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        if st.fractional_scale.is_null() && factor > 0 {
            apply_scale_change(st, (factor as u32) * DEFAULT_SCALE_120);
        }
    }
}

unsafe extern "C" fn on_surface_noop_obj(_: *mut c_void, _: *mut c_void, _: *mut c_void) {}
unsafe extern "C" fn on_surface_noop_u32(_: *mut c_void, _: *mut c_void, _: u32) {}
unsafe extern "C" fn on_decoration_configure(_: *mut c_void, _: *mut c_void, _: u32) {}

unsafe extern "C" fn on_xdg_surface_configure(
    data: *mut c_void,
    xdg_surface: *mut c_void,
    serial: u32,
) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        let ver = wl_proxy_get_version(xdg_surface);
        wl_proxy_marshal_flags(
            xdg_surface,
            XDG_SURFACE_ACK_CONFIGURE,
            ptr::null(),
            ver,
            0,
            serial,
        );
        if let Some(logical) = st.pending_logical.take() {
            st.logical_size = logical;
        }
        sync_surface_scale(st);
        let phys = scale_physical_size(st.logical_size, st.scale_120);
        if st.size != phys {
            st.size = phys;
            st.events.push(WindowEvent::Resized(phys));
        }
        st.configured = true;
        st.events.push(WindowEvent::RedrawRequested);
    }
}

unsafe extern "C" fn on_toplevel_configure(
    data: *mut c_void,
    _: *mut c_void,
    width: i32,
    height: i32,
    states: *const WlArray,
) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        if width > 0 && height > 0 {
            st.pending_logical = Some(PhysicalSize::new(width as u32, height as u32));
            st.has_compositor_size = true;
        }
        if !states.is_null() && !(*states).data.is_null() {
            let count = (*states).size / size_of::<u32>();
            let slice = std::slice::from_raw_parts((*states).data.cast::<u32>(), count);
            st.maximized = slice.contains(&1); // XDG_TOPLEVEL_STATE_MAXIMIZED
            st.fullscreen = slice.contains(&2).then_some(Fullscreen::Borderless(None));
        }
    }
}

unsafe extern "C" fn on_toplevel_close(data: *mut c_void, _: *mut c_void) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        st.events.push(WindowEvent::CloseRequested);
    }
}

unsafe extern "C" fn on_toplevel_bounds(_: *mut c_void, _: *mut c_void, _: i32, _: i32) {}
unsafe extern "C" fn on_toplevel_caps(_: *mut c_void, _: *mut c_void, _: *const WlArray) {}

unsafe extern "C" fn on_seat_caps(data: *mut c_void, seat: *mut c_void, caps: u32) {
    unsafe {
        let state = &mut *data.cast::<SharedState>();
        if caps & 1 != 0 && state.pointer.is_null() {
            bind_pointer(state, seat, data);
        }
        if caps & 2 != 0 && state.keyboard.is_null() {
            bind_keyboard(state, seat, data);
        }
    }
}

unsafe fn bind_pointer(st: &mut SharedState, seat: *mut c_void, data: *mut c_void) {
    let pointer = unsafe {
        wl_proxy_marshal_flags(
            seat,
            WL_SEAT_GET_POINTER,
            &wl_pointer_interface,
            wl_proxy_get_version(seat),
            0,
            ptr::null_mut::<c_void>(),
        )
    };
    st.pointer = pointer;
    if !pointer.is_null() {
        unsafe {
            wl_proxy_add_listener(pointer, (&raw const POINTER_LISTENER).cast(), data);
        }
    }
}

unsafe fn bind_keyboard(st: &mut SharedState, seat: *mut c_void, data: *mut c_void) {
    let keyboard = unsafe {
        wl_proxy_marshal_flags(
            seat,
            WL_SEAT_GET_KEYBOARD,
            &wl_keyboard_interface,
            wl_proxy_get_version(seat),
            0,
            ptr::null_mut::<c_void>(),
        )
    };
    st.keyboard = keyboard;
    if !keyboard.is_null() {
        unsafe {
            wl_proxy_add_listener(keyboard, (&raw const KEYBOARD_LISTENER).cast(), data);
        }
    }
}

unsafe extern "C" fn on_seat_name(_: *mut c_void, _: *mut c_void, _: *const c_char) {}

unsafe extern "C" fn on_kb_keymap(
    data: *mut c_void,
    _: *mut c_void,
    format: u32,
    fd: c_int,
    size: u32,
) {
    unsafe {
        if format == 1 && size > 0 {
            let mapped = libc::mmap(ptr::null_mut(), size as usize, 1, 2, fd, 0);
            if mapped != libc::MAP_FAILED {
                let bytes = std::slice::from_raw_parts(mapped.cast::<u8>(), size as usize);
                if let Ok(cstr) = CStr::from_bytes_until_nul(bytes) {
                    let st = &mut *data.cast::<SharedState>();
                    st.xkb.set_keymap_from_str(cstr);
                }
                libc::munmap(mapped, size as usize);
            }
        }
        libc::close(fd);
    }
}

unsafe extern "C" fn on_kb_enter(
    data: *mut c_void,
    _: *mut c_void,
    _: u32,
    _: *mut c_void,
    _: *const WlArray,
) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        st.events.push(WindowEvent::Focused(true));
    }
}

unsafe extern "C" fn on_kb_leave(data: *mut c_void, _: *mut c_void, _: u32, _: *mut c_void) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        st.repeat.active_key = None;
        st.events.push(WindowEvent::Focused(false));
    }
}

unsafe extern "C" fn on_kb_key(
    data: *mut c_void,
    _: *mut c_void,
    _: u32,
    _: u32,
    key: u32,
    state: u32,
) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        let xkb_code = key + 8;
        let pressed = state == 1;
        let ev_state = if pressed {
            ElementState::Pressed
        } else {
            ElementState::Released
        };
        let key_ev: KeyEvent = st.xkb.key_event(xkb_code, ev_state, false);
        if pressed && st.xkb.key_repeats(xkb_code) && st.repeat.rate_hz > 0 {
            let delay = Duration::from_millis(st.repeat.delay_ms.max(1) as u64);
            st.repeat.active_key = Some((xkb_code, Instant::now() + delay));
        } else if !pressed && st.repeat.active_key.is_some_and(|(k, _)| k == xkb_code) {
            st.repeat.active_key = None;
        }
        st.events.push(WindowEvent::KeyboardInput { event: key_ev });
    }
}

unsafe extern "C" fn on_kb_mods(
    data: *mut c_void,
    _: *mut c_void,
    _: u32,
    depressed: u32,
    latched: u32,
    locked: u32,
    group: u32,
) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        let mods = st.xkb.update_mods(depressed, latched, locked, group, 0, 0);
        if mods != st.last_mods {
            st.last_mods = mods;
            st.events.push(WindowEvent::ModifiersChanged(mods));
        }
    }
}

unsafe extern "C" fn on_kb_repeat(data: *mut c_void, _: *mut c_void, rate: i32, delay: i32) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        st.repeat.rate_hz = rate;
        st.repeat.delay_ms = delay;
    }
}

unsafe extern "C" fn on_ptr_enter(
    data: *mut c_void,
    _: *mut c_void,
    serial: u32,
    _: *mut c_void,
    x: i32,
    y: i32,
) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        let scale = st.scale_factor();
        st.pointer_serial = serial;
        let pos = PhysicalPosition::new(f64::from(x) / 256.0 * scale, f64::from(y) / 256.0 * scale);
        st.pointer_pos = pos;
        st.events.push(WindowEvent::CursorMoved { position: pos });
    }
}

unsafe extern "C" fn on_ptr_leave(data: *mut c_void, _: *mut c_void, _: u32, _: *mut c_void) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        st.events.push(WindowEvent::CursorLeft);
    }
}

unsafe extern "C" fn on_ptr_motion(data: *mut c_void, _: *mut c_void, _: u32, x: i32, y: i32) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        let scale = st.scale_factor();
        let pos = PhysicalPosition::new(f64::from(x) / 256.0 * scale, f64::from(y) / 256.0 * scale);
        st.pointer_pos = pos;
        st.events.push(WindowEvent::CursorMoved { position: pos });
    }
}

unsafe extern "C" fn on_ptr_button(
    data: *mut c_void,
    _: *mut c_void,
    serial: u32,
    _: u32,
    button: u32,
    state: u32,
) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        st.pointer_serial = serial;
        let btn = match button {
            0x110 => MouseButton::Left,
            0x111 => MouseButton::Right,
            0x112 => MouseButton::Middle,
            0x113 => MouseButton::Back,
            0x114 => MouseButton::Forward,
            other => MouseButton::Other(other as u16),
        };
        let ev_state = if state == 1 {
            ElementState::Pressed
        } else {
            ElementState::Released
        };
        st.events.push(WindowEvent::MouseInput {
            state: ev_state,
            button: btn,
        });
    }
}

unsafe extern "C" fn on_ptr_axis(data: *mut c_void, _: *mut c_void, _: u32, axis: u32, value: i32) {
    unsafe {
        let st = &mut *data.cast::<SharedState>();
        let v = -(f64::from(value) / 256.0) * st.scale_factor();
        let delta = if axis == 0 {
            MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, v))
        } else {
            MouseScrollDelta::PixelDelta(PhysicalPosition::new(v, 0.0))
        };
        st.events.push(WindowEvent::MouseWheel { delta });
    }
}

unsafe extern "C" fn on_ptr_noop_0(_: *mut c_void, _: *mut c_void) {}
unsafe extern "C" fn on_ptr_noop_1(_: *mut c_void, _: *mut c_void, _: u32) {}
unsafe extern "C" fn on_ptr_noop_2(_: *mut c_void, _: *mut c_void, _: u32, _: u32) {}
unsafe extern "C" fn on_ptr_noop_2i(_: *mut c_void, _: *mut c_void, _: u32, _: i32) {}

static REGISTRY_LISTENER: RegistryListener = RegistryListener {
    global: Some(on_registry_global),
    global_remove: Some(on_registry_remove),
};
static SURFACE_LISTENER: SurfaceListener = SurfaceListener {
    enter: Some(on_surface_noop_obj),
    leave: Some(on_surface_noop_obj),
    preferred_buffer_scale: Some(on_surface_preferred_scale),
    preferred_buffer_transform: Some(on_surface_noop_u32),
};
static FRACTIONAL_SCALE_LISTENER: FractionalScaleListener = FractionalScaleListener {
    preferred_scale: Some(on_fractional_scale),
};
static DECORATION_LISTENER: DecorationListener = DecorationListener {
    configure: Some(on_decoration_configure),
};
static WM_BASE_LISTENER: XdgWmBaseListener = XdgWmBaseListener {
    ping: Some(on_wm_ping),
};
static XDG_SURFACE_LISTENER: XdgSurfaceListener = XdgSurfaceListener {
    configure: Some(on_xdg_surface_configure),
};
static XDG_TOPLEVEL_LISTENER: XdgToplevelListener = XdgToplevelListener {
    configure: Some(on_toplevel_configure),
    close: Some(on_toplevel_close),
    configure_bounds: Some(on_toplevel_bounds),
    wm_capabilities: Some(on_toplevel_caps),
};
static SEAT_LISTENER: SeatListener = SeatListener {
    capabilities: Some(on_seat_caps),
    name: Some(on_seat_name),
};
static KEYBOARD_LISTENER: KeyboardListener = KeyboardListener {
    keymap: Some(on_kb_keymap),
    enter: Some(on_kb_enter),
    leave: Some(on_kb_leave),
    key: Some(on_kb_key),
    modifiers: Some(on_kb_mods),
    repeat_info: Some(on_kb_repeat),
};
static POINTER_LISTENER: PointerListener = PointerListener {
    enter: Some(on_ptr_enter),
    leave: Some(on_ptr_leave),
    motion: Some(on_ptr_motion),
    button: Some(on_ptr_button),
    axis: Some(on_ptr_axis),
    frame: Some(on_ptr_noop_0),
    axis_source: Some(on_ptr_noop_1),
    axis_stop: Some(on_ptr_noop_2),
    axis_discrete: Some(on_ptr_noop_2i),
};

/// Нативное Wayland-окно с `xdg_toplevel`.
pub(crate) struct WaylandWindow {
    pub(crate) display: *mut c_void,
    pub(crate) surface: *mut c_void,
    registry: *mut c_void,
    xdg_surface: *mut c_void,
    toplevel: *mut c_void,
    state: Box<SharedState>,
}

// SAFETY: управляется из главного потока событий.
unsafe impl Send for WaylandWindow {}
unsafe impl Sync for WaylandWindow {}

unsafe fn attach_surface_helpers(
    st: &mut SharedState,
    st_ptr: *mut SharedState,
    surface: *mut c_void,
    toplevel: *mut c_void,
    decorations: bool,
) {
    st.surface = surface;
    unsafe {
        add_surface_listener(st_ptr, surface);
    }
    unsafe {
        create_viewport(st, surface);
    }
    unsafe {
        create_fractional_scale(st, st_ptr, surface);
    }
    unsafe {
        create_decoration(st, st_ptr, toplevel, decorations);
    }
}

unsafe fn add_surface_listener(state: *mut SharedState, surface: *mut c_void) {
    unsafe {
        wl_proxy_add_listener(surface, (&raw const SURFACE_LISTENER).cast(), state.cast());
    }
}

unsafe fn create_viewport(st: &mut SharedState, surface: *mut c_void) {
    if st.viewporter.is_null() {
        return;
    }
    st.viewport = unsafe {
        wl_proxy_marshal_flags(
            st.viewporter,
            WP_VIEWPORTER_GET_VIEWPORT,
            &WP_VIEWPORT_INTERFACE,
            wl_proxy_get_version(st.viewporter),
            0,
            ptr::null_mut::<c_void>(),
            surface,
        )
    };
}

unsafe fn create_fractional_scale(
    st: &mut SharedState,
    data: *mut SharedState,
    surface: *mut c_void,
) {
    if st.fractional_manager.is_null() {
        return;
    }
    let scale = unsafe {
        wl_proxy_marshal_flags(
            st.fractional_manager,
            WP_FRACTIONAL_GET,
            &WP_FRACTIONAL_SCALE_INTERFACE,
            wl_proxy_get_version(st.fractional_manager),
            0,
            ptr::null_mut::<c_void>(),
            surface,
        )
    };
    if !scale.is_null() {
        unsafe {
            wl_proxy_add_listener(
                scale,
                (&raw const FRACTIONAL_SCALE_LISTENER).cast(),
                data.cast(),
            );
        }
    }
    st.fractional_scale = scale;
}

unsafe fn create_decoration(
    st: &mut SharedState,
    data: *mut SharedState,
    toplevel: *mut c_void,
    decorations: bool,
) {
    if st.decoration_manager.is_null() {
        return;
    }
    let decoration = unsafe {
        wl_proxy_marshal_flags(
            st.decoration_manager,
            ZXDG_DEC_MANAGER_GET,
            &ZXDG_TOPLEVEL_DECORATION_INTERFACE,
            wl_proxy_get_version(st.decoration_manager),
            0,
            ptr::null_mut::<c_void>(),
            toplevel,
        )
    };
    if decoration.is_null() {
        return;
    }
    unsafe { add_decoration_listener(decoration, data) };
    set_decoration_mode(decoration, decorations);
    st.decoration = decoration;
}

unsafe fn add_decoration_listener(decoration: *mut c_void, data: *mut SharedState) {
    unsafe {
        wl_proxy_add_listener(
            decoration,
            (&raw const DECORATION_LISTENER).cast(),
            data.cast(),
        );
    }
}

fn set_decoration_mode(decoration: *mut c_void, decorations: bool) {
    let mode = if decorations {
        ZXDG_MODE_SERVER_SIDE
    } else {
        ZXDG_MODE_CLIENT_SIDE
    };
    unsafe {
        wl_proxy_marshal_flags(
            decoration,
            ZXDG_DEC_SET_MODE,
            ptr::null(),
            wl_proxy_get_version(decoration),
            0,
            mode,
        );
    }
}

fn connect_wayland() -> Result<*mut c_void, String> {
    let display = unsafe { wl_display_connect(ptr::null()) };
    if display.is_null() {
        Err("wl_display_connect вернул NULL".to_owned())
    } else {
        Ok(display)
    }
}

fn discover_globals(
    display: *mut c_void,
    state: &mut Box<SharedState>,
) -> Result<*mut c_void, String> {
    let registry = unsafe { create_display_registry(display)? };
    let pointer = &mut **state as *mut SharedState;
    unsafe {
        install_registry_listener(registry, pointer);
    }
    unsafe {
        wl_display_roundtrip(display);
        wl_display_roundtrip(display);
    }
    if state.compositor.is_null() || state.wm_base.is_null() {
        unsafe {
            wl_proxy_destroy(registry);
            wl_display_disconnect(display);
        }
        return Err("Композитор не предоставил wl_compositor или xdg_wm_base".to_owned());
    }
    Ok(registry)
}

unsafe fn create_display_registry(display: *mut c_void) -> Result<*mut c_void, String> {
    let registry = unsafe {
        wl_proxy_marshal_flags(
            display,
            WL_DISPLAY_GET_REGISTRY,
            &wl_registry_interface,
            wl_proxy_get_version(display),
            0,
            ptr::null_mut::<c_void>(),
        )
    };
    if registry.is_null() {
        Err("не удалось получить Wayland registry".to_owned())
    } else {
        Ok(registry)
    }
}

unsafe fn install_registry_listener(registry: *mut c_void, state: *mut SharedState) {
    unsafe {
        wl_proxy_add_listener(
            registry,
            (&raw const REGISTRY_LISTENER).cast(),
            state.cast(),
        );
    }
}

fn create_shell(
    state: &mut SharedState,
    title: &str,
    app_id: &str,
    decorations: bool,
) -> (*mut c_void, *mut c_void, *mut c_void) {
    unsafe { create_shell_proxies(state, title, app_id, decorations) }
}

unsafe fn create_shell_proxies(
    state: &mut SharedState,
    title: &str,
    app_id: &str,
    decorations: bool,
) -> (*mut c_void, *mut c_void, *mut c_void) {
    let data = (state as *mut SharedState).cast::<c_void>();
    let surface = unsafe { make_surface(state.compositor) };
    let xdg_surface = unsafe { make_xdg_surface(state.wm_base, surface, data) };
    let toplevel = unsafe { make_toplevel(xdg_surface, data) };
    let state_ptr = state as *mut SharedState;
    unsafe {
        attach_surface_helpers(state, state_ptr, surface, toplevel, decorations);
        set_shell_identity(toplevel, title, app_id);
        commit_surface(surface);
    }
    (surface, xdg_surface, toplevel)
}

unsafe fn make_surface(compositor: *mut c_void) -> *mut c_void {
    unsafe {
        wl_proxy_marshal_flags(
            compositor,
            WL_COMPOSITOR_CREATE_SURFACE,
            &wl_surface_interface,
            wl_proxy_get_version(compositor),
            0,
            ptr::null_mut::<c_void>(),
        )
    }
}

unsafe fn make_xdg_surface(
    wm: *mut c_void,
    surface: *mut c_void,
    data: *mut c_void,
) -> *mut c_void {
    let xdg = unsafe {
        wl_proxy_marshal_flags(
            wm,
            XDG_WM_BASE_GET_XDG_SURFACE,
            &XDG_SURFACE_INTERFACE,
            wl_proxy_get_version(wm),
            0,
            ptr::null_mut::<c_void>(),
            surface,
        )
    };
    unsafe {
        wl_proxy_add_listener(xdg, (&raw const XDG_SURFACE_LISTENER).cast(), data);
    }
    xdg
}

unsafe fn make_toplevel(xdg: *mut c_void, data: *mut c_void) -> *mut c_void {
    let top = unsafe {
        wl_proxy_marshal_flags(
            xdg,
            XDG_SURFACE_GET_TOPLEVEL,
            &XDG_TOPLEVEL_INTERFACE,
            wl_proxy_get_version(xdg),
            0,
            ptr::null_mut::<c_void>(),
        )
    };
    unsafe {
        wl_proxy_add_listener(top, (&raw const XDG_TOPLEVEL_LISTENER).cast(), data);
    }
    top
}

unsafe fn set_shell_identity(top: *mut c_void, title: &str, app_id: &str) {
    let version = unsafe { wl_proxy_get_version(top) };
    if let Ok(title) = CString::new(title) {
        unsafe {
            wl_proxy_marshal_flags(
                top,
                XDG_TOPLEVEL_SET_TITLE,
                ptr::null(),
                version,
                0,
                title.as_ptr(),
            );
        }
    }
    if let Ok(app_id) = CString::new(app_id) {
        unsafe {
            wl_proxy_marshal_flags(
                top,
                XDG_TOPLEVEL_SET_APP_ID,
                ptr::null(),
                version,
                0,
                app_id.as_ptr(),
            );
        }
    }
}

unsafe fn commit_surface(surface: *mut c_void) {
    unsafe {
        wl_proxy_marshal_flags(
            surface,
            WL_SURFACE_COMMIT,
            ptr::null(),
            wl_proxy_get_version(surface),
            0,
        );
    }
}

impl WaylandWindow {
    /// Подключается к Wayland-композитору и создаёт `xdg_toplevel` окно.
    pub(crate) fn new(
        title: &str,
        app_id: &str,
        width: u32,
        height: u32,
        decorations: bool,
    ) -> Result<Self, String> {
        let xkb = Xkb::new_default()
            .ok_or_else(|| "не удалось инициализировать libxkbcommon".to_owned())?;
        let size = PhysicalSize::new(width.max(100), height.max(100));
        let display = connect_wayland()?;
        let mut state = Box::new(SharedState::initial(xkb, size));
        let registry = discover_globals(display, &mut state)?;
        let (surface, xdg_surface, toplevel) = create_shell(&mut state, title, app_id, decorations);
        Ok(Self {
            display,
            surface,
            registry,
            xdg_surface,
            toplevel,
            state,
        })
    }

    pub(crate) fn fd(&self) -> c_int {
        // SAFETY: `self.display` валиден.
        unsafe { wl_display_get_fd(self.display) }
    }

    pub(crate) fn flush(&self) {
        // SAFETY: `self.display` валиден.
        unsafe {
            wl_display_flush(self.display);
        }
    }

    pub(crate) fn prepare_read(&self) -> bool {
        // SAFETY: стандартная схема poll + wl_display_prepare_read.
        unsafe { wl_display_prepare_read(self.display) == 0 }
    }

    pub(crate) fn read_events(&self) {
        // SAFETY: вызывается только после успешного prepare_read + poll.
        unsafe {
            wl_display_read_events(self.display);
        }
    }

    pub(crate) fn cancel_read(&self) {
        // SAFETY: вызывается, если poll не вернул чтение на fd.
        unsafe {
            wl_display_cancel_read(self.display);
        }
    }

    pub(crate) fn dispatch_and_drain(&mut self, out: &mut Vec<WindowEvent>) {
        // SAFETY: `self.display` валиден.
        unsafe {
            wl_display_dispatch_pending(self.display);
        }
        if let Some((code, next_at)) = self.state.repeat.active_key {
            let now = Instant::now();
            if now >= next_at {
                let ev = self.state.xkb.key_event(code, ElementState::Pressed, true);
                self.state
                    .events
                    .push(WindowEvent::KeyboardInput { event: ev });
                let step =
                    Duration::from_micros(1_000_000 / self.state.repeat.rate_hz.max(1) as u64);
                self.state.repeat.active_key = Some((code, now + step));
            }
        }
        out.append(&mut self.state.events);
    }

    pub(crate) fn next_repeat_at(&self) -> Option<Instant> {
        self.state.repeat.active_key.map(|(_, t)| t)
    }

    pub(crate) fn inner_size(&self) -> PhysicalSize<u32> {
        self.state.size
    }

    pub(crate) fn set_title(&self, title: &str) {
        if let Ok(c) = CString::new(title) {
            // SAFETY: `self.toplevel` валиден.
            unsafe {
                let ver = wl_proxy_get_version(self.toplevel);
                wl_proxy_marshal_flags(
                    self.toplevel,
                    XDG_TOPLEVEL_SET_TITLE,
                    ptr::null(),
                    ver,
                    0,
                    c.as_ptr(),
                );
                wl_display_flush(self.display);
            }
        }
    }

    pub(crate) fn set_minimized(&self) {
        // SAFETY: `self.toplevel` валиден.
        unsafe {
            let ver = wl_proxy_get_version(self.toplevel);
            wl_proxy_marshal_flags(
                self.toplevel,
                XDG_TOPLEVEL_SET_MINIMIZED,
                ptr::null(),
                ver,
                0,
            );
            wl_display_flush(self.display);
        }
    }

    pub(crate) fn is_maximized(&self) -> bool {
        self.state.maximized
    }

    pub(crate) fn set_maximized(&self, maximized: bool) {
        // SAFETY: `self.toplevel` валиден.
        unsafe {
            let ver = wl_proxy_get_version(self.toplevel);
            let op = if maximized {
                XDG_TOPLEVEL_SET_MAXIMIZED
            } else {
                XDG_TOPLEVEL_UNSET_MAXIMIZED
            };
            wl_proxy_marshal_flags(self.toplevel, op, ptr::null(), ver, 0);
            wl_display_flush(self.display);
        }
    }

    pub(crate) fn fullscreen(&self) -> Option<Fullscreen> {
        self.state.fullscreen
    }

    pub(crate) fn set_fullscreen(&self, fs: Option<Fullscreen>) {
        // SAFETY: `self.toplevel` валиден.
        unsafe {
            let ver = wl_proxy_get_version(self.toplevel);
            if fs.is_some() {
                wl_proxy_marshal_flags(
                    self.toplevel,
                    XDG_TOPLEVEL_SET_FULLSCREEN,
                    ptr::null(),
                    ver,
                    0,
                    ptr::null_mut::<c_void>(),
                );
            } else {
                wl_proxy_marshal_flags(
                    self.toplevel,
                    XDG_TOPLEVEL_UNSET_FULLSCREEN,
                    ptr::null(),
                    ver,
                    0,
                );
            }
            wl_display_flush(self.display);
        }
    }

    pub(crate) fn drag_window(&self) -> Result<(), ()> {
        if self.state.seat.is_null() {
            return Err(());
        }
        // SAFETY: `self.toplevel`, `self.state.seat` и serial валидны.
        unsafe {
            let ver = wl_proxy_get_version(self.toplevel);
            wl_proxy_marshal_flags(
                self.toplevel,
                XDG_TOPLEVEL_MOVE,
                ptr::null(),
                ver,
                0,
                self.state.seat,
                self.state.pointer_serial,
            );
            wl_display_flush(self.display);
        }
        Ok(())
    }

    pub(crate) fn drag_resize_window(&self, dir: ResizeDirection) -> Result<(), ()> {
        if self.state.seat.is_null() {
            return Err(());
        }
        let edge = resize_edge(dir);
        unsafe {
            let version = wl_proxy_get_version(self.toplevel);
            wl_proxy_marshal_flags(
                self.toplevel,
                XDG_TOPLEVEL_RESIZE,
                ptr::null(),
                version,
                0,
                self.state.seat,
                self.state.pointer_serial,
                edge,
            );
            wl_display_flush(self.display);
        }
        Ok(())
    }

    pub(crate) fn scale_factor(&self) -> f64 {
        self.state.scale_factor()
    }

    pub(crate) fn set_decorations(&self, decorations: bool) {
        if self.state.decoration.is_null() {
            return;
        }
        let mode = if decorations {
            ZXDG_MODE_SERVER_SIDE
        } else {
            ZXDG_MODE_CLIENT_SIDE
        };
        // SAFETY: `self.state.decoration` валиден и жив до `toplevel`.
        unsafe {
            let ver = wl_proxy_get_version(self.state.decoration);
            wl_proxy_marshal_flags(
                self.state.decoration,
                ZXDG_DEC_SET_MODE,
                ptr::null(),
                ver,
                0,
                mode,
            );
            wl_display_flush(self.display);
        }
    }

    pub(crate) fn request_inner_size(
        &mut self,
        size: PhysicalSize<u32>,
    ) -> Option<PhysicalSize<u32>> {
        if self.state.has_compositor_size {
            return None;
        }
        let s120 = self.state.scale_120;
        let logical = PhysicalSize::new(
            unscale_dimension(size.width, s120),
            unscale_dimension(size.height, s120),
        );
        self.state.logical_size = logical;
        let phys = scale_physical_size(logical, s120);
        self.state.size = phys;
        // SAFETY: `viewport`/`surface` валидны на время жизни окна.
        unsafe { sync_surface_scale(&self.state) };
        self.state.events.push(WindowEvent::Resized(phys));
        None
    }
}

impl Drop for WaylandWindow {
    fn drop(&mut self) {
        unsafe {
            destroy_optional_surface_objects(&self.state);
        }
        unsafe {
            destroy_shell_objects(self.toplevel, self.xdg_surface, self.surface);
        }
        unsafe {
            destroy_globals(&self.state, self.registry);
        }
        unsafe {
            wl_display_disconnect(self.display);
        }
    }
}

fn resize_edge(dir: ResizeDirection) -> u32 {
    match dir {
        ResizeDirection::North => 1,
        ResizeDirection::South => 2,
        ResizeDirection::West => 4,
        ResizeDirection::NorthWest => 5,
        ResizeDirection::SouthWest => 6,
        ResizeDirection::East => 8,
        ResizeDirection::NorthEast => 9,
        ResizeDirection::SouthEast => 10,
    }
}

unsafe fn destroy_optional_surface_objects(state: &SharedState) {
    unsafe {
        destroy_proxy_request(state.decoration, ZXDG_DEC_DESTROY);
    }
    unsafe {
        destroy_proxy_request(state.fractional_scale, WP_FRACTIONAL_DESTROY);
    }
    unsafe {
        destroy_proxy_request(state.viewport, WP_VIEWPORT_DESTROY);
    }
}

unsafe fn destroy_proxy_request(proxy: *mut c_void, opcode: u32) {
    if proxy.is_null() {
        return;
    }
    unsafe {
        wl_proxy_marshal_flags(
            proxy,
            opcode,
            ptr::null(),
            wl_proxy_get_version(proxy),
            WL_MARSHAL_FLAG_DESTROY,
        );
    }
}

unsafe fn destroy_shell_objects(
    toplevel: *mut c_void,
    surface: *mut c_void,
    wl_surface: *mut c_void,
) {
    unsafe {
        destroy_proxy_request(toplevel, XDG_TOPLEVEL_DESTROY);
    }
    unsafe {
        destroy_proxy_request(surface, XDG_SURFACE_DESTROY);
    }
    unsafe {
        destroy_proxy_request(wl_surface, WL_SURFACE_DESTROY);
    }
}

unsafe fn destroy_globals(state: &SharedState, registry: *mut c_void) {
    for proxy in [
        state.keyboard,
        state.pointer,
        state.seat,
        state.decoration_manager,
        state.fractional_manager,
        state.viewporter,
        state.wm_base,
        state.compositor,
        registry,
    ] {
        if !proxy.is_null() {
            unsafe {
                wl_proxy_destroy(proxy);
            }
        }
    }
}

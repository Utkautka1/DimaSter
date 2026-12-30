//! Описание Wayland-протоколов дробного масштабирования (`wp_fractional_scale_v1`,
//! `wp_viewporter`) и серверных декораций (`zxdg_decoration_manager_v1`),
//! а также математика округления логических и физических размеров окна.

use std::ffi::{c_char, c_int, c_void};
use std::ptr;

use crate::platform::types::PhysicalSize;

pub(super) const WP_VIEWPORTER_GET_VIEWPORT: u32 = 1;
pub(super) const WP_VIEWPORT_DESTROY: u32 = 0;
pub(super) const WP_VIEWPORT_SET_DESTINATION: u32 = 2;

pub(super) const WP_FRACTIONAL_GET: u32 = 1;
pub(super) const WP_FRACTIONAL_DESTROY: u32 = 0;

pub(super) const ZXDG_DEC_MANAGER_GET: u32 = 1;
pub(super) const ZXDG_DEC_DESTROY: u32 = 0;
pub(super) const ZXDG_DEC_SET_MODE: u32 = 1;
pub(super) const ZXDG_MODE_CLIENT_SIDE: u32 = 1;
pub(super) const ZXDG_MODE_SERVER_SIDE: u32 = 2;

pub(super) const WL_SURFACE_SET_BUFFER_SCALE: u32 = 8;

/// Числитель масштаба по умолчанию (`120 / 120 = 1.0x`).
pub(super) const DEFAULT_SCALE_120: u32 = 120;

#[repr(C)]
pub(super) struct WlMessage {
    pub(super) name: *const c_char,
    pub(super) signature: *const c_char,
    pub(super) types: *const *const WlInterface,
}

#[repr(C)]
pub(super) struct WlInterface {
    pub(super) name: *const c_char,
    pub(super) version: c_int,
    pub(super) method_count: c_int,
    pub(super) methods: *const WlMessage,
    pub(super) event_count: c_int,
    pub(super) events: *const WlMessage,
}

// SAFETY: статические описания протокола Wayland неизменяемы и потокобезопасны.
unsafe impl Sync for WlMessage {}
unsafe impl Sync for WlInterface {}

#[repr(transparent)]
pub(super) struct SyncTypes<const N: usize>(pub(super) [*const WlInterface; N]);
unsafe impl<const N: usize> Sync for SyncTypes<N> {}

static NULL_0: SyncTypes<0> = SyncTypes([]);
static NULL_4: SyncTypes<4> = SyncTypes([ptr::null(); 4]);

#[link(name = "wayland-client")]
unsafe extern "C" {
    static wl_surface_interface: WlInterface;
}

static VIEWPORT_TYPES: SyncTypes<2> = SyncTypes([
    &raw const WP_VIEWPORT_INTERFACE,
    &raw const wl_surface_interface,
]);

static VIEWPORTER_METHODS: [WlMessage; 2] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_0.0.as_ptr(),
    },
    WlMessage {
        name: c"get_viewport".as_ptr(),
        signature: c"no".as_ptr(),
        types: VIEWPORT_TYPES.0.as_ptr(),
    },
];

pub(super) static WP_VIEWPORTER_INTERFACE: WlInterface = WlInterface {
    name: c"wp_viewporter".as_ptr(),
    version: 1,
    method_count: 2,
    methods: VIEWPORTER_METHODS.as_ptr(),
    event_count: 0,
    events: ptr::null(),
};

static VIEWPORT_METHODS: [WlMessage; 3] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_0.0.as_ptr(),
    },
    WlMessage {
        name: c"set_source".as_ptr(),
        signature: c"ffff".as_ptr(),
        types: NULL_4.0.as_ptr(),
    },
    WlMessage {
        name: c"set_destination".as_ptr(),
        signature: c"ii".as_ptr(),
        types: NULL_4.0.as_ptr(),
    },
];

pub(super) static WP_VIEWPORT_INTERFACE: WlInterface = WlInterface {
    name: c"wp_viewport".as_ptr(),
    version: 1,
    method_count: 3,
    methods: VIEWPORT_METHODS.as_ptr(),
    event_count: 0,
    events: ptr::null(),
};

static FRACT_TYPES: SyncTypes<2> = SyncTypes([
    &raw const WP_FRACTIONAL_SCALE_INTERFACE,
    &raw const wl_surface_interface,
]);

static FRACT_MANAGER_METHODS: [WlMessage; 2] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_0.0.as_ptr(),
    },
    WlMessage {
        name: c"get_fractional_scale".as_ptr(),
        signature: c"no".as_ptr(),
        types: FRACT_TYPES.0.as_ptr(),
    },
];

pub(super) static WP_FRACTIONAL_SCALE_MANAGER_INTERFACE: WlInterface = WlInterface {
    name: c"wp_fractional_scale_manager_v1".as_ptr(),
    version: 1,
    method_count: 2,
    methods: FRACT_MANAGER_METHODS.as_ptr(),
    event_count: 0,
    events: ptr::null(),
};

static FRACT_METHODS: [WlMessage; 1] = [WlMessage {
    name: c"destroy".as_ptr(),
    signature: c"".as_ptr(),
    types: NULL_0.0.as_ptr(),
}];
static FRACT_EVENTS: [WlMessage; 1] = [WlMessage {
    name: c"preferred_scale".as_ptr(),
    signature: c"u".as_ptr(),
    types: NULL_4.0.as_ptr(),
}];

pub(super) static WP_FRACTIONAL_SCALE_INTERFACE: WlInterface = WlInterface {
    name: c"wp_fractional_scale_v1".as_ptr(),
    version: 1,
    method_count: 1,
    methods: FRACT_METHODS.as_ptr(),
    event_count: 1,
    events: FRACT_EVENTS.as_ptr(),
};

static DEC_TYPES: SyncTypes<2> =
    SyncTypes([&raw const ZXDG_TOPLEVEL_DECORATION_INTERFACE, ptr::null()]);

static DEC_MANAGER_METHODS: [WlMessage; 2] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_0.0.as_ptr(),
    },
    WlMessage {
        name: c"get_toplevel_decoration".as_ptr(),
        signature: c"no".as_ptr(),
        types: DEC_TYPES.0.as_ptr(),
    },
];

pub(super) static ZXDG_DECORATION_MANAGER_INTERFACE: WlInterface = WlInterface {
    name: c"zxdg_decoration_manager_v1".as_ptr(),
    version: 2,
    method_count: 2,
    methods: DEC_MANAGER_METHODS.as_ptr(),
    event_count: 0,
    events: ptr::null(),
};

static DEC_METHODS: [WlMessage; 3] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_0.0.as_ptr(),
    },
    WlMessage {
        name: c"set_mode".as_ptr(),
        signature: c"u".as_ptr(),
        types: NULL_4.0.as_ptr(),
    },
    WlMessage {
        name: c"unset_mode".as_ptr(),
        signature: c"".as_ptr(),
        types: NULL_0.0.as_ptr(),
    },
];
static DEC_EVENTS: [WlMessage; 1] = [WlMessage {
    name: c"configure".as_ptr(),
    signature: c"u".as_ptr(),
    types: NULL_4.0.as_ptr(),
}];

pub(super) static ZXDG_TOPLEVEL_DECORATION_INTERFACE: WlInterface = WlInterface {
    name: c"zxdg_toplevel_decoration_v1".as_ptr(),
    version: 2,
    method_count: 3,
    methods: DEC_METHODS.as_ptr(),
    event_count: 1,
    events: DEC_EVENTS.as_ptr(),
};

#[repr(C)]
pub(super) struct SurfaceListener {
    pub(super) enter: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>,
    pub(super) leave: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>,
    pub(super) preferred_buffer_scale: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, i32)>,
    pub(super) preferred_buffer_transform:
        Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32)>,
}

#[repr(C)]
pub(super) struct FractionalScaleListener {
    pub(super) preferred_scale: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32)>,
}

#[repr(C)]
pub(super) struct DecorationListener {
    pub(super) configure: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32)>,
}

/// Переводит одну логическую координату в физические пиксели по стандарту `fractional-scale-v1`.
/// Округление half-away-from-zero (`(logical * scale_120 + 60) / 120`) совпадает с композиторами.
pub(super) fn scale_dimension(logical: u32, scale_120: u32) -> u32 {
    let s = u64::from(scale_120.max(60));
    ((u64::from(logical) * s + 60) / 120).max(1) as u32
}

/// Обратное преобразование физического размера в логические единицы композитора.
pub(super) fn unscale_dimension(physical: u32, scale_120: u32) -> u32 {
    let s = u64::from(scale_120.max(60));
    ((u64::from(physical) * 120 + s / 2) / s).max(1) as u32
}

/// Вычисляет физический размер буфера из логического размера `xdg_toplevel`.
pub(super) fn scale_physical_size(logical: PhysicalSize<u32>, scale_120: u32) -> PhysicalSize<u32> {
    PhysicalSize::new(
        scale_dimension(logical.width, scale_120),
        scale_dimension(logical.height, scale_120),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_fractional_sizes_as_compositor() {
        // 1600 * 1.6 (192/120) = 2560; 1000 * 1.6 = 1600
        let size = scale_physical_size(PhysicalSize::new(1600, 1000), 192);
        assert_eq!(size, PhysicalSize::new(2560, 1600));
        // 101 * 1.5 (180/120) = 151.5 -> 152 (half away from zero)
        assert_eq!(scale_dimension(101, 180), 152);
        assert_eq!(unscale_dimension(2560, 192), 1600);
    }
}

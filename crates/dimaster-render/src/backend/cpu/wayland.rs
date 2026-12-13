//! Прямой вывод CPU-кадра в Wayland через `wl_shm` с альфа-каналом.
//!
//! Не использует сторонние Rust-крейты (`wayland-client`, `wayland-backend`,
//! `memmap2`, `rustix`): работает напрямую через системную библиотеку
//! `libwayland-client` и системные вызовы `memfd_create`/`mmap`.
//! Соединение и `wl_surface` принадлежат winit: здесь своя `wl_event_queue`
//! поверх чужого дисплея, чтобы не отбирать события у окна.

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

use crate::backend::cpu::raster::Canvas;

const BUFFERS: usize = 2;
const MFD_CLOEXEC: c_uint = 0x0001;
const MFD_ALLOW_SEALING: c_uint = 0x0002;
const F_ADD_SEALS: c_int = 1033;
const F_SEAL_SHRINK: c_int = 0x0002;
const PROT_READ: c_int = 1;
const PROT_WRITE: c_int = 2;
const MAP_SHARED: c_int = 1;
const WL_SHM_FORMAT_ARGB8888: u32 = 0;
const WL_MARSHAL_FLAG_DESTROY: u32 = 1 << 0;

const WL_DISPLAY_GET_REGISTRY: u32 = 1;
const WL_REGISTRY_BIND: u32 = 0;
const WL_SHM_CREATE_POOL: u32 = 0;
const WL_SHM_POOL_CREATE_BUFFER: u32 = 0;
const WL_SHM_POOL_DESTROY: u32 = 1;
const WL_BUFFER_DESTROY: u32 = 0;
const WL_SURFACE_ATTACH: u32 = 1;
const WL_SURFACE_DAMAGE: u32 = 2;
const WL_SURFACE_COMMIT: u32 = 6;
const WL_SURFACE_DAMAGE_BUFFER: u32 = 9;

#[repr(C)]
struct WlInterface {
    _opaque: [u8; 0],
}

#[repr(C)]
struct WlRegistryListener {
    global: Option<
        unsafe extern "C" fn(
            data: *mut c_void,
            registry: *mut c_void,
            name: u32,
            interface: *const c_char,
            version: u32,
        ),
    >,
    global_remove:
        Option<unsafe extern "C" fn(data: *mut c_void, registry: *mut c_void, name: u32)>,
}

#[repr(C)]
struct WlBufferListener {
    release: Option<unsafe extern "C" fn(data: *mut c_void, buffer: *mut c_void)>,
}

#[link(name = "wayland-client")]
unsafe extern "C" {
    static wl_registry_interface: WlInterface;
    static wl_shm_interface: WlInterface;
    static wl_shm_pool_interface: WlInterface;
    static wl_buffer_interface: WlInterface;

    fn wl_display_create_queue(display: *mut c_void) -> *mut c_void;
    fn wl_event_queue_destroy(queue: *mut c_void);
    fn wl_display_roundtrip_queue(display: *mut c_void, queue: *mut c_void) -> c_int;
    fn wl_display_dispatch_queue_pending(display: *mut c_void, queue: *mut c_void) -> c_int;
    fn wl_display_flush(display: *mut c_void) -> c_int;

    fn wl_proxy_create_wrapper(proxy: *mut c_void) -> *mut c_void;
    fn wl_proxy_wrapper_destroy(proxy_wrapper: *mut c_void);
    fn wl_proxy_set_queue(proxy: *mut c_void, queue: *mut c_void);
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

struct RegistryBind {
    shm_name: Option<u32>,
}

unsafe extern "C" fn on_global(
    data: *mut c_void,
    _registry: *mut c_void,
    name: u32,
    interface: *const c_char,
    _version: u32,
) {
    if data.is_null() || interface.is_null() {
        return;
    }
    // SAFETY: `data` указывает на `RegistryBind`, `interface` — валидная C-строка от Wayland.
    unsafe {
        if CStr::from_ptr(interface).to_bytes() == b"wl_shm" {
            (*data.cast::<RegistryBind>()).shm_name = Some(name);
        }
    }
}

unsafe extern "C" fn on_global_remove(_: *mut c_void, _: *mut c_void, _: u32) {}

unsafe extern "C" fn on_buffer_release(data: *mut c_void, _buffer: *mut c_void) {
    if data.is_null() {
        return;
    }
    // SAFETY: `data` — `Arc::into_raw` от `Arc<AtomicBool>`.
    unsafe {
        let flag = &*data.cast::<AtomicBool>();
        flag.store(true, Ordering::Release);
    }
}

static REGISTRY_LISTENER: WlRegistryListener = WlRegistryListener {
    global: Some(on_global),
    global_remove: Some(on_global_remove),
};

static BUFFER_LISTENER: WlBufferListener = WlBufferListener {
    release: Some(on_buffer_release),
};

struct Buffer {
    wl_buffer: *mut c_void,
    fd: c_int,
    ptr: *mut u32,
    byte_len: usize,
    size: (u32, u32),
    free: Arc<AtomicBool>,
    free_raw: *const AtomicBool,
    age: usize,
}

impl Buffer {
    fn new(shm: *mut c_void, queue: *mut c_void, size: (u32, u32)) -> Option<Self> {
        let geometry = buffer_dimensions(size)?;
        let (fd, ptr) = alloc_shm(geometry.3)?;
        let free = Arc::new(AtomicBool::new(true));
        let free_raw = Arc::into_raw(free.clone());
        let buffer = create_buffer(shm, queue, fd, geometry, free_raw);
        let Some(wl_buffer) = buffer else {
            unsafe { drop(Arc::from_raw(free_raw)) };
            unsafe { cleanup_shm(fd, ptr, geometry.3) };
            return None;
        };
        Some(Self {
            wl_buffer,
            fd,
            ptr,
            byte_len: geometry.3,
            size,
            free,
            free_raw,
            age: 0,
        })
    }

    fn pixels_mut(&mut self) -> &mut [u32] {
        let len = self.size.0 as usize * self.size.1 as usize;
        // SAFETY: `self.ptr` указывает на `self.byte_len` байт.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, len) }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: уничтожаем `wl_buffer`, маппинг и raw `Arc` в порядке обратном созданию.
        unsafe {
            let ver = wl_proxy_get_version(self.wl_buffer);
            wl_proxy_marshal_flags(
                self.wl_buffer,
                WL_BUFFER_DESTROY,
                ptr::null(),
                ver,
                WL_MARSHAL_FLAG_DESTROY,
            );
            cleanup_shm(self.fd, self.ptr, self.byte_len);
            drop(Arc::from_raw(self.free_raw));
        }
    }
}

fn buffer_dimensions(size: (u32, u32)) -> Option<(i32, i32, i32, usize)> {
    let width = i32::try_from(size.0).ok()?;
    let height = i32::try_from(size.1).ok()?;
    let stride = width.checked_mul(4)?;
    let byte_len = usize::try_from(stride.checked_mul(height)?).ok()?;
    (byte_len > 0 && byte_len <= super::MAX_FRAME_BYTES)
        .then_some((width, height, stride, byte_len))
}

fn create_buffer(
    shm: *mut c_void,
    queue: *mut c_void,
    fd: c_int,
    geometry: (i32, i32, i32, usize),
    free_raw: *const AtomicBool,
) -> Option<*mut c_void> {
    let (width, height, stride, byte_len) = geometry;
    let pool = make_pool(shm, fd, byte_len)?;
    let buffer = make_wl_buffer(pool, width, height, stride);
    destroy_pool(pool);
    if buffer.is_null() || !add_release_listener(buffer, queue, free_raw) {
        if !buffer.is_null() {
            destroy_wl_buffer(buffer);
        }
        return None;
    }
    Some(buffer)
}

fn make_pool(shm: *mut c_void, fd: c_int, byte_len: usize) -> Option<*mut c_void> {
    unsafe {
        let pool = wl_proxy_marshal_flags(
            shm,
            WL_SHM_CREATE_POOL,
            &wl_shm_pool_interface,
            wl_proxy_get_version(shm),
            0,
            ptr::null_mut::<c_void>(),
            fd,
            byte_len as i32,
        );
        (!pool.is_null()).then_some(pool)
    }
}

fn make_wl_buffer(pool: *mut c_void, width: i32, height: i32, stride: i32) -> *mut c_void {
    unsafe {
        wl_proxy_marshal_flags(
            pool,
            WL_SHM_POOL_CREATE_BUFFER,
            &wl_buffer_interface,
            wl_proxy_get_version(pool),
            0,
            ptr::null_mut::<c_void>(),
            0i32,
            width,
            height,
            stride,
            WL_SHM_FORMAT_ARGB8888,
        )
    }
}

fn destroy_pool(pool: *mut c_void) {
    unsafe {
        wl_proxy_marshal_flags(
            pool,
            WL_SHM_POOL_DESTROY,
            ptr::null(),
            wl_proxy_get_version(pool),
            WL_MARSHAL_FLAG_DESTROY,
        );
    }
}

fn add_release_listener(buffer: *mut c_void, queue: *mut c_void, data: *const AtomicBool) -> bool {
    unsafe {
        wl_proxy_set_queue(buffer, queue);
        wl_proxy_add_listener(
            buffer,
            (&raw const BUFFER_LISTENER).cast::<*const c_void>(),
            data.cast_mut().cast::<c_void>(),
        ) == 0
    }
}

fn destroy_wl_buffer(buffer: *mut c_void) {
    unsafe {
        wl_proxy_marshal_flags(
            buffer,
            WL_BUFFER_DESTROY,
            ptr::null(),
            wl_proxy_get_version(buffer),
            WL_MARSHAL_FLAG_DESTROY,
        );
    }
}

fn alloc_shm(byte_len: usize) -> Option<(c_int, *mut u32)> {
    let name = c"dimaster-frame".as_ptr();
    // SAFETY: валидная C-строка и флаги memfd_create.
    unsafe {
        let fd = libc::memfd_create(name, MFD_CLOEXEC | MFD_ALLOW_SEALING);
        if fd < 0 {
            return None;
        }
        if libc::ftruncate(fd, byte_len as libc::off_t) != 0 {
            libc::close(fd);
            return None;
        }
        let _ = libc::fcntl(fd, F_ADD_SEALS, F_SEAL_SHRINK);
        let mapped = libc::mmap(
            ptr::null_mut(),
            byte_len,
            PROT_READ | PROT_WRITE,
            MAP_SHARED,
            fd,
            0,
        );
        if mapped == libc::MAP_FAILED {
            libc::close(fd);
            return None;
        }
        Some((fd, mapped.cast::<u32>()))
    }
}

unsafe fn cleanup_shm(fd: c_int, ptr: *mut u32, byte_len: usize) {
    // SAFETY: вызывается при очистке/Drop для валидных fd и mapped ptr.
    unsafe {
        libc::munmap(ptr.cast::<c_void>(), byte_len);
        libc::close(fd);
    }
}

/// Поверхность вывода кадра в окно Wayland через `wl_shm`.
pub(crate) struct Shm<D, W> {
    buffers: Vec<Buffer>,
    shm: *mut c_void,
    queue: *mut c_void,
    display: *mut c_void,
    surface: *mut c_void,
    _window: W,
    _display: D,
}

impl<D: HasDisplayHandle, W: HasWindowHandle> Shm<D, W> {
    /// `None` — это не Wayland или композитор не отдал `wl_shm`.
    pub(crate) fn new(display_owner: D, window_owner: W) -> Option<Self> {
        let RawDisplayHandle::Wayland(d) = display_owner.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(w) = window_owner.window_handle().ok()?.as_raw() else {
            return None;
        };
        let display = d.display.as_ptr();
        let surface = w.surface.as_ptr();
        let (queue, shm) = bind_shm(display)?;
        Some(Self {
            buffers: Vec::new(),
            shm,
            queue,
            display,
            surface,
            _window: window_owner,
            _display: display_owner,
        })
    }

    fn acquire(&mut self, size: (u32, u32)) -> Option<usize> {
        if unsafe { wl_display_dispatch_queue_pending(self.display, self.queue) } < 0 {
            return None;
        }
        self.buffers.retain(|buffer| buffer.size == size);
        let mut rounds = 0;
        loop {
            if let Some(index) = self
                .buffers
                .iter()
                .position(|buffer| buffer.free.load(Ordering::Acquire))
            {
                return Some(index);
            }
            if !self.wait_for_buffer(size, &mut rounds)? {
                return None;
            }
        }
    }

    fn wait_for_buffer(&mut self, size: (u32, u32), rounds: &mut u8) -> Option<bool> {
        if self.buffers.len() < BUFFERS {
            self.buffers.push(Buffer::new(self.shm, self.queue, size)?);
            return Some(true);
        }
        if *rounds >= 3 {
            return Some(false);
        }
        let result = unsafe { wl_display_roundtrip_queue(self.display, self.queue) };
        if result < 0 {
            return None;
        }
        *rounds += 1;
        Some(true)
    }

    fn show(&mut self, index: usize) -> bool {
        for buffer in self.buffers.iter_mut().filter(|buffer| buffer.age > 0) {
            buffer.age += 1;
        }
        let buffer = &mut self.buffers[index];
        buffer.age = 1;
        buffer.free.store(false, Ordering::Release);
        show_buffer(self.surface, buffer.wl_buffer, self.display)
    }

    /// Даёт нарисовать кадр и показывает его; `false` — кадр пропущен.
    pub(crate) fn frame(
        &mut self,
        size: (u32, u32),
        paint: &mut dyn FnMut(Canvas<'_>, usize),
    ) -> bool {
        if size.0 == 0 || size.1 == 0 {
            return true;
        }
        let Some(index) = self.acquire(size) else {
            return false;
        };
        let age = self.buffers[index].age;
        let canvas = Canvas {
            pixels: self.buffers[index].pixels_mut(),
            width: size.0 as usize,
            height: size.1 as usize,
            clip: 0..size.1 as usize,
        };
        paint(canvas, age);
        self.show(index)
    }
}

fn show_buffer(surface: *mut c_void, buffer: *mut c_void, display: *mut c_void) -> bool {
    unsafe {
        let version = wl_proxy_get_version(surface);
        wl_proxy_marshal_flags(
            surface,
            WL_SURFACE_ATTACH,
            ptr::null(),
            version,
            0,
            buffer,
            0i32,
            0i32,
        );
        damage_surface(surface, version);
        wl_proxy_marshal_flags(surface, WL_SURFACE_COMMIT, ptr::null(), version, 0);
        wl_display_flush(display) >= 0
    }
}

fn damage_surface(surface: *mut c_void, version: u32) {
    unsafe {
        let opcode = if version >= 4 {
            WL_SURFACE_DAMAGE_BUFFER
        } else {
            WL_SURFACE_DAMAGE
        };
        wl_proxy_marshal_flags(
            surface,
            opcode,
            ptr::null(),
            version,
            0,
            0i32,
            0i32,
            i32::MAX,
            i32::MAX,
        );
    }
}

impl<D, W> Drop for Shm<D, W> {
    fn drop(&mut self) {
        self.buffers.clear();
        // SAFETY: уничтожаем `shm` и нашу очередь, затем сбрасываем дисплей.
        unsafe {
            wl_proxy_destroy(self.shm);
            wl_event_queue_destroy(self.queue);
            wl_display_flush(self.display);
        }
    }
}

fn bind_shm(display: *mut c_void) -> Option<(*mut c_void, *mut c_void)> {
    let queue = unsafe { wl_display_create_queue(display) };
    if queue.is_null() {
        return None;
    }
    let registry = match create_registry(display, queue) {
        Some(registry) => registry,
        None => {
            unsafe { wl_event_queue_destroy(queue) };
            return None;
        }
    };
    let shm = bind_shared_memory(display, queue, registry);
    unsafe {
        wl_proxy_destroy(registry);
    }
    match shm {
        Some(shm) => Some((queue, shm)),
        None => {
            unsafe { wl_event_queue_destroy(queue) };
            None
        }
    }
}

fn create_registry(display: *mut c_void, queue: *mut c_void) -> Option<*mut c_void> {
    unsafe {
        let wrapper = wl_proxy_create_wrapper(display);
        if wrapper.is_null() {
            return None;
        }
        wl_proxy_set_queue(wrapper, queue);
        let registry = wl_proxy_marshal_flags(
            wrapper,
            WL_DISPLAY_GET_REGISTRY,
            &wl_registry_interface,
            wl_proxy_get_version(display),
            0,
            ptr::null_mut::<c_void>(),
        );
        wl_proxy_wrapper_destroy(wrapper);
        (!registry.is_null()).then_some(registry)
    }
}

fn bind_shared_memory(
    display: *mut c_void,
    queue: *mut c_void,
    registry: *mut c_void,
) -> Option<*mut c_void> {
    let name = lookup_shm_global(display, queue, registry)?;
    bind_shm_global(registry, name)
}

fn lookup_shm_global(
    display: *mut c_void,
    queue: *mut c_void,
    registry: *mut c_void,
) -> Option<u32> {
    let mut state = RegistryBind { shm_name: None };
    let listener = unsafe {
        wl_proxy_add_listener(
            registry,
            (&raw const REGISTRY_LISTENER).cast::<*const c_void>(),
            (&raw mut state).cast::<c_void>(),
        )
    };
    if listener != 0 || unsafe { wl_display_roundtrip_queue(display, queue) } < 0 {
        return None;
    }
    state.shm_name
}

fn bind_shm_global(registry: *mut c_void, name: u32) -> Option<*mut c_void> {
    let shm = unsafe {
        wl_proxy_marshal_flags(
            registry,
            WL_REGISTRY_BIND,
            &wl_shm_interface,
            1,
            0,
            name,
            c"wl_shm".as_ptr(),
            1u32,
            ptr::null_mut::<c_void>(),
        )
    };
    (!shm.is_null()).then_some(shm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shm_buffer_geometry_obeys_the_cpu_memory_budget() {
        assert_eq!(buffer_dimensions((0, 10)), None);
        assert!(buffer_dimensions((8192, 8192)).is_some());
        assert_eq!(buffer_dimensions((8193, 8192)), None);
    }
}

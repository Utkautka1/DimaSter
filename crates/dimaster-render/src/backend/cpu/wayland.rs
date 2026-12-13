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
        let width = i32::try_from(size.0).ok()?;
        let height = i32::try_from(size.1).ok()?;
        let stride = width.checked_mul(4)?;
        let byte_len = usize::try_from(stride.checked_mul(height)?).ok()?;
        if byte_len == 0 {
            return None;
        }
        let (fd, ptr) = alloc_shm(byte_len)?;
        let free = Arc::new(AtomicBool::new(true));
        let free_raw = Arc::into_raw(free.clone());
        // SAFETY: `shm` и `queue` валидны, `fd` открыт и запечатан.
        unsafe {
            let shm_ver = wl_proxy_get_version(shm);
            let pool = wl_proxy_marshal_flags(
                shm,
                WL_SHM_CREATE_POOL,
                &wl_shm_pool_interface,
                shm_ver,
                0,
                ptr::null_mut::<c_void>(),
                fd,
                byte_len as i32,
            );
            if pool.is_null() {
                drop(Arc::from_raw(free_raw));
                cleanup_shm(fd, ptr, byte_len);
                return None;
            }
            let pool_ver = wl_proxy_get_version(pool);
            let wl_buffer = wl_proxy_marshal_flags(
                pool,
                WL_SHM_POOL_CREATE_BUFFER,
                &wl_buffer_interface,
                pool_ver,
                0,
                ptr::null_mut::<c_void>(),
                0i32,
                width,
                height,
                stride,
                WL_SHM_FORMAT_ARGB8888,
            );
            wl_proxy_marshal_flags(
                pool,
                WL_SHM_POOL_DESTROY,
                ptr::null(),
                pool_ver,
                WL_MARSHAL_FLAG_DESTROY,
            );
            if wl_buffer.is_null() {
                drop(Arc::from_raw(free_raw));
                cleanup_shm(fd, ptr, byte_len);
                return None;
            }
            wl_proxy_set_queue(wl_buffer, queue);
            wl_proxy_add_listener(
                wl_buffer,
                (&raw const BUFFER_LISTENER).cast::<*const c_void>(),
                free_raw.cast_mut().cast::<c_void>(),
            );
            Some(Self {
                wl_buffer,
                fd,
                ptr,
                byte_len,
                size,
                free,
                free_raw,
                age: 0,
            })
        }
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
        // SAFETY: `display` и `queue` валидны на время жизни `Shm`.
        unsafe {
            if wl_display_dispatch_queue_pending(self.display, self.queue) < 0 {
                return None;
            }
        }
        self.buffers.retain(|b| b.size == size);
        let mut rounds = 0u8;
        loop {
            if let Some(idx) = self
                .buffers
                .iter()
                .position(|b| b.free.load(Ordering::Acquire))
            {
                return Some(idx);
            }
            if self.buffers.len() < BUFFERS {
                self.buffers.push(Buffer::new(self.shm, self.queue, size)?);
            } else if rounds >= 3 {
                return None;
            } else {
                // SAFETY: синхронизируемся только по нашей очереди `self.queue`.
                let rc = unsafe { wl_display_roundtrip_queue(self.display, self.queue) };
                if rc < 0 {
                    return None;
                }
                rounds += 1;
            }
        }
    }

    fn show(&mut self, index: usize) -> bool {
        for buffer in self.buffers.iter_mut().filter(|b| b.age > 0) {
            buffer.age += 1;
        }
        let buffer = &mut self.buffers[index];
        buffer.age = 1;
        buffer.free.store(false, Ordering::Release);
        // SAFETY: `surface`, `wl_buffer` и `display` валидны.
        unsafe {
            let ver = wl_proxy_get_version(self.surface);
            wl_proxy_marshal_flags(
                self.surface,
                WL_SURFACE_ATTACH,
                ptr::null(),
                ver,
                0,
                buffer.wl_buffer,
                0i32,
                0i32,
            );
            let dmg = if ver >= 4 {
                WL_SURFACE_DAMAGE_BUFFER
            } else {
                WL_SURFACE_DAMAGE
            };
            wl_proxy_marshal_flags(
                self.surface,
                dmg,
                ptr::null(),
                ver,
                0,
                0i32,
                0i32,
                i32::MAX,
                i32::MAX,
            );
            wl_proxy_marshal_flags(self.surface, WL_SURFACE_COMMIT, ptr::null(), ver, 0);
            wl_display_flush(self.display) >= 0
        }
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
    // SAFETY: используем wrapper + отдельную очередь, чтобы не мешать winit.
    unsafe {
        let queue = wl_display_create_queue(display);
        if queue.is_null() {
            return None;
        }
        let wrapper = wl_proxy_create_wrapper(display);
        if wrapper.is_null() {
            wl_event_queue_destroy(queue);
            return None;
        }
        wl_proxy_set_queue(wrapper, queue);
        let reg_ver = wl_proxy_get_version(display);
        let registry = wl_proxy_marshal_flags(
            wrapper,
            WL_DISPLAY_GET_REGISTRY,
            &wl_registry_interface,
            reg_ver,
            0,
            ptr::null_mut::<c_void>(),
        );
        wl_proxy_wrapper_destroy(wrapper);
        if registry.is_null() {
            wl_event_queue_destroy(queue);
            return None;
        }
        let mut state = RegistryBind { shm_name: None };
        wl_proxy_add_listener(
            registry,
            (&raw const REGISTRY_LISTENER).cast::<*const c_void>(),
            (&raw mut state).cast::<c_void>(),
        );
        let rc = wl_display_roundtrip_queue(display, queue);
        if rc < 0 || state.shm_name.is_none() {
            wl_proxy_destroy(registry);
            wl_event_queue_destroy(queue);
            return None;
        }
        let shm = wl_proxy_marshal_flags(
            registry,
            WL_REGISTRY_BIND,
            &wl_shm_interface,
            1,
            0,
            state.shm_name.unwrap(),
            c"wl_shm".as_ptr(),
            1u32,
            ptr::null_mut::<c_void>(),
        );
        wl_proxy_destroy(registry);
        if shm.is_null() {
            wl_event_queue_destroy(queue);
            return None;
        }
        Some((queue, shm))
    }
}

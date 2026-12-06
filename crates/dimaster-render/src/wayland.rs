//! Вывод CPU-кадра в Wayland через `wl_shm` с альфа-каналом.
//!
//! `softbuffer` отдаёт только XRGB, поэтому прозрачность окна требует своих
//! буферов `ARGB8888`. Пиксели — с умноженной альфой, как у поверхности GPU.
//! Соединение и `wl_surface` принадлежат winit: здесь своя очередь событий
//! поверх чужого дисплея, чтобы не отбирать события у окна.

use std::fs::File;
use std::os::fd::AsFd;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use memmap2::MmapMut;
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_buffer, wl_registry, wl_shm, wl_shm_pool, wl_surface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop};
use wgpu::rwh::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

use crate::raster::Canvas;

// один буфер на экране, второй рисуется
const BUFFERS: usize = 2;

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: wl_shm_pool::WlShmPool);

impl Dispatch<wl_buffer::WlBuffer, Arc<AtomicBool>> for State {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        free: &Arc<AtomicBool>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            free.store(true, Ordering::Release);
        }
    }
}

// общая с композитором память под один кадр
struct Buffer {
    buffer: wl_buffer::WlBuffer,
    map: MmapMut,
    size: (u32, u32),
    free: Arc<AtomicBool>,
    // сколько кадров назад показан; 0 — ещё не рисовали
    age: usize,
}

impl Buffer {
    fn new(shm: &wl_shm::WlShm, qh: &QueueHandle<State>, size: (u32, u32)) -> Option<Self> {
        let (width, height) = (i32::try_from(size.0).ok()?, i32::try_from(size.1).ok()?);
        let stride = width.checked_mul(4)?;
        let length = stride.checked_mul(height)?;
        let file = memory(u64::try_from(length).ok()?)?;
        // SAFETY: файл анонимный и запечатан от уменьшения
        let map = unsafe { MmapMut::map_mut(&file) }.ok()?;
        let free = Arc::new(AtomicBool::new(true));
        let pool = shm.create_pool(file.as_fd(), length, qh, ());
        let format = wl_shm::Format::Argb8888;
        let buffer = pool.create_buffer(0, width, height, stride, format, qh, free.clone());
        pool.destroy();
        Some(Self {
            buffer,
            map,
            size,
            free,
            age: 0,
        })
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

fn memory(length: u64) -> Option<File> {
    use rustix::fs::{MemfdFlags, SealFlags, fcntl_add_seals, memfd_create};
    let flags = MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING;
    let file = File::from(memfd_create("dimaster-frame", flags).ok()?);
    file.set_len(length).ok()?;
    fcntl_add_seals(&file, SealFlags::SHRINK).ok()?;
    Some(file)
}

/// Поверхность окна winit с собственными буферами.
pub(crate) struct Shm<D, W> {
    buffers: Vec<Buffer>,
    shm: wl_shm::WlShm,
    queue: EventQueue<State>,
    surface: wl_surface::WlSurface,
    connection: Connection,
    // указатели выше живут не дольше окна и дисплея, поэтому поля последние
    _window: W,
    _display: D,
}

impl<D: HasDisplayHandle, W: HasWindowHandle> Shm<D, W> {
    /// `None` — это не Wayland или композитор не отдал `wl_shm`.
    pub(crate) fn new(display: D, window: W) -> Option<Self> {
        let connection = connect(&display)?;
        let (globals, queue) = registry_queue_init::<State>(&connection).ok()?;
        let shm = globals.bind(&queue.handle(), 1..=1, ()).ok()?;
        let surface = adopt(&connection, &window)?;
        Some(Self {
            buffers: Vec::new(),
            shm,
            queue,
            surface,
            connection,
            _window: window,
            _display: display,
        })
    }

    // свободный буфер нужного размера; не зависаем навечно, если композитор скрыл окно
    fn acquire(&mut self, size: (u32, u32)) -> Option<usize> {
        self.queue.dispatch_pending(&mut State).ok()?;
        self.buffers.retain(|b| b.size == size);
        let mut rounds = 0u8;
        loop {
            let free = |b: &Buffer| b.free.load(Ordering::Acquire);
            if let Some(index) = self.buffers.iter().position(free) {
                return Some(index);
            }
            if self.buffers.len() < BUFFERS {
                let buffer = Buffer::new(&self.shm, &self.queue.handle(), size)?;
                self.buffers.push(buffer);
            } else if rounds >= 3 || self.queue.roundtrip(&mut State).is_err() {
                return None;
            } else {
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
        self.surface.attach(Some(&buffer.buffer), 0, 0);
        if self.surface.version() >= 4 {
            self.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
        } else {
            self.surface.damage(0, 0, i32::MAX, i32::MAX);
        }
        self.surface.commit();
        self.connection.flush().is_ok()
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
        let buffer = &mut self.buffers[index];
        let (width, height) = (size.0 as usize, size.1 as usize);
        let canvas = Canvas {
            pixels: bytemuck::cast_slice_mut(&mut buffer.map[..]),
            width,
            height,
            clip: 0..height,
        };
        paint(canvas, buffer.age);
        self.show(index)
    }
}

impl<D, W> Drop for Shm<D, W> {
    fn drop(&mut self) {
        self.buffers.clear();
        let _ = self.connection.flush();
    }
}

fn connect(display: &impl HasDisplayHandle) -> Option<Connection> {
    let RawDisplayHandle::Wayland(handle) = display.display_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: дисплей жив, пока `Shm` держит его владельца
    let backend = unsafe { Backend::from_foreign_display(handle.display.as_ptr().cast()) };
    Some(Connection::from_backend(backend))
}

fn adopt(connection: &Connection, window: &impl HasWindowHandle) -> Option<wl_surface::WlSurface> {
    let RawWindowHandle::Wayland(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    let pointer = handle.surface.as_ptr().cast();
    // SAFETY: указатель на `wl_surface` живого окна, которое держит `Shm`
    let id = unsafe { ObjectId::from_ptr(wl_surface::WlSurface::interface(), pointer) }.ok()?;
    wl_surface::WlSurface::from_id(connection, id).ok()
}

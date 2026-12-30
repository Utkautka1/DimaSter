//! Прямой вывод CPU-кадра на X11 через системную библиотеку `libX11` (`XPutImage`).
//!
//! Заменяет сторонний крейт `softbuffer`, использует реальные `visual` и `depth`
//! окна через `XGetWindowAttributes` и передаёт 32-битные пиксели `0xAARRGGBB`.

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::mem::MaybeUninit;
use std::ptr;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

use crate::backend::cpu::raster::Canvas;
use crate::backend::{RenderError, fail};

const Z_PIXMAP: c_int = 2;

#[repr(C)]
struct XImage {
    _opaque: [u8; 0],
}

#[repr(C)]
struct XWindowAttributes {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    border_width: c_int,
    depth: c_int,
    visual: *mut c_void,
    root: c_ulong,
    class: c_int,
    bit_gravity: c_int,
    win_gravity: c_int,
    backing_store: c_int,
    backing_planes: c_ulong,
    backing_pixel: c_ulong,
    save_under: c_int,
    colormap: c_ulong,
    map_installed: c_int,
    map_state: c_int,
    all_event_masks: c_long,
    your_event_mask: c_long,
    do_not_propagate_mask: c_long,
    override_redirect: c_int,
    screen: *mut c_void,
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XGetWindowAttributes(
        display: *mut c_void,
        window: c_ulong,
        attrs: *mut XWindowAttributes,
    ) -> c_int;
    fn XCreateGC(
        display: *mut c_void,
        drawable: c_ulong,
        valuemask: c_ulong,
        values: *mut c_void,
    ) -> *mut c_void;
    fn XFreeGC(display: *mut c_void, gc: *mut c_void) -> c_int;
    fn XCreateImage(
        display: *mut c_void,
        visual: *mut c_void,
        depth: c_uint,
        format: c_int,
        offset: c_int,
        data: *mut c_char,
        width: c_uint,
        height: c_uint,
        bitmap_pad: c_int,
        bytes_per_line: c_int,
    ) -> *mut XImage;
    fn XPutImage(
        display: *mut c_void,
        drawable: c_ulong,
        gc: *mut c_void,
        image: *mut XImage,
        src_x: c_int,
        src_y: c_int,
        dest_x: c_int,
        dest_y: c_int,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    fn XFlush(display: *mut c_void) -> c_int;
    fn XFree(data: *mut c_void) -> c_int;
}

/// Поверхность вывода кадра в окно X11 через `XPutImage`.
pub(crate) struct X11Surface<D, W> {
    display: *mut c_void,
    window: c_ulong,
    gc: *mut c_void,
    visual: *mut c_void,
    depth: c_uint,
    pixels: Vec<u32>,
    size: (u32, u32),
    _window_owner: W,
    _display_owner: D,
}

impl<D: HasDisplayHandle, W: HasWindowHandle> X11Surface<D, W> {
    /// Создаёт X11-поверхность из системных дескрипторов окна и дисплея.
    pub(crate) fn new(display_owner: D, window_owner: W) -> Result<Self, RenderError> {
        let display = extract_x11_display(&display_owner)?;
        let window = extract_x11_window(&window_owner)?;
        // SAFETY: `display` и `window` валидны, `gc` создаётся для конкретного окна и его depth.
        let (visual, depth, gc) = unsafe {
            let mut attrs = MaybeUninit::<XWindowAttributes>::uninit();
            if XGetWindowAttributes(display, window, attrs.as_mut_ptr()) == 0 {
                return Err(fail("XGetWindowAttributes failed"));
            }
            let attrs = attrs.assume_init();
            let gc = XCreateGC(display, window, 0, ptr::null_mut());
            if gc.is_null() {
                return Err(fail("XCreateGC failed"));
            }
            (attrs.visual, attrs.depth as c_uint, gc)
        };
        Ok(Self {
            display,
            window,
            gc,
            visual,
            depth,
            pixels: Vec::new(),
            size: (0, 0),
            _window_owner: window_owner,
            _display_owner: display_owner,
        })
    }

    /// Рисует кадр в локальный буфер и отправляет его в X11 через `XPutImage`.
    pub(crate) fn draw(
        &mut self,
        size: (u32, u32),
        paint: &mut dyn FnMut(Canvas<'_>, usize),
    ) -> bool {
        let (w, h) = (size.0 as usize, size.1 as usize);
        if w == 0 || h == 0 {
            return true;
        }
        let Some(pixel_count) = w.checked_mul(h) else {
            return false;
        };
        let Some(byte_len) = pixel_count.checked_mul(std::mem::size_of::<u32>()) else {
            return false;
        };
        if byte_len > super::MAX_FRAME_BYTES {
            return false;
        }
        let age = self.prepare_buffer(size, pixel_count);
        let canvas = Canvas {
            pixels: &mut self.pixels,
            width: w,
            height: h,
            clip: 0..h,
        };
        paint(canvas, age);
        self.put_image(size.0, size.1)
    }

    fn prepare_buffer(&mut self, size: (u32, u32), len: usize) -> usize {
        if self.size != size || self.pixels.len() != len {
            self.pixels.resize(len, 0);
            self.size = size;
            return 0;
        }
        1
    }

    fn put_image(&mut self, width: u32, height: u32) -> bool {
        let Some(image) = self.create_image(width, height) else {
            return false;
        };
        self.submit_image(image, width, height);
        true
    }

    fn create_image(&mut self, width: u32, height: u32) -> Option<*mut XImage> {
        let bytes_per_line = c_int::try_from(width.checked_mul(4)?).ok()?;
        // SAFETY: pixel storage remains owned by `self` until XPutImage completes.
        let image = unsafe {
            XCreateImage(
                self.display,
                self.visual,
                self.depth,
                Z_PIXMAP,
                0,
                self.pixels.as_mut_ptr().cast::<c_char>(),
                width,
                height,
                32,
                bytes_per_line,
            )
        };
        (!image.is_null()).then_some(image)
    }

    fn submit_image(&mut self, image: *mut XImage, width: u32, height: u32) {
        // SAFETY: XImage refers to this surface's live pixel vector and is freed before return.
        unsafe {
            XPutImage(
                self.display,
                self.window,
                self.gc,
                image,
                0,
                0,
                0,
                0,
                width,
                height,
            );
            XFree(image.cast::<c_void>());
            XFlush(self.display);
        }
    }
}

impl<D, W> Drop for X11Surface<D, W> {
    fn drop(&mut self) {
        // SAFETY: `self.gc` принадлежит `self.display` и не освобождался ранее.
        unsafe {
            XFreeGC(self.display, self.gc);
        }
    }
}

fn extract_x11_display<D: HasDisplayHandle>(owner: &D) -> Result<*mut c_void, RenderError> {
    let handle = owner.display_handle().map_err(fail)?;
    match handle.as_raw() {
        RawDisplayHandle::Xlib(h) => h
            .display
            .map(|p| p.as_ptr())
            .ok_or_else(|| fail("Xlib display pointer is null")),
        _ => Err(fail("Ожидался Xlib/X11 display для CPU-вывода")),
    }
}

fn extract_x11_window<W: HasWindowHandle>(owner: &W) -> Result<c_ulong, RenderError> {
    let handle = owner.window_handle().map_err(fail)?;
    match handle.as_raw() {
        RawWindowHandle::Xlib(h) => Ok(h.window),
        RawWindowHandle::Xcb(h) => Ok(c_ulong::from(h.window.get())),
        _ => Err(fail("Ожидалось X11 окно для CPU-вывода")),
    }
}

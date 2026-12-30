//! Прямой вывод CPU-кадра на macOS через CoreGraphics и QuartzCore (`CALayer`).
//!
//! Не требует сторонних крейтов (`core-graphics`, `objc2`): вызывает системные
//! фреймворки напрямую и передаёт `CGImageRef` в `layer.contents` у `NSView`,
//! полученного из `RawWindowHandle::AppKit`. Все дескрипторы CoreFoundation и
//! CoreGraphics завёрнуты в RAII-обёртки для гарантированного освобождения.

use std::ffi::{c_char, c_void};
use std::ptr;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawWindowHandle};

use crate::backend::cpu::macos_convert::{PixelLayout, buffer_byte_len, convert_argb_to_bytes};
use crate::backend::cpu::raster::Canvas;
use crate::backend::{RenderError, fail};

// kCGImageAlphaPremultipliedFirst (2) | kCGBitmapByteOrder32Little (2 << 12).
// Задаёт нативный для macOS порядок байт BGRA32 с предумноженной альфой.
const BITMAP_INFO_BGRA32_PREMUL: u32 = 2 | (2 << 12);
const CG_RENDERING_INTENT_DEFAULT: i32 = 0;

type CfAllocatorRef = *const c_void;
type CfDataRef = *const c_void;
type CgColorSpaceRef = *mut c_void;
type CgDataProviderRef = *mut c_void;
type CgImageRef = *mut c_void;
type ObjCId = *mut c_void;
type ObjCSel = *mut c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataCreate(allocator: CfAllocatorRef, bytes: *const u8, length: isize) -> CfDataRef;
    fn CFRelease(cf: *const c_void);
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> CgColorSpaceRef;
    fn CGColorSpaceRelease(space: CgColorSpaceRef);
    fn CGDataProviderCreateWithCFData(data: CfDataRef) -> CgDataProviderRef;
    fn CGDataProviderRelease(provider: CgDataProviderRef);
    fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        space: CgColorSpaceRef,
        bitmap_info: u32,
        provider: CgDataProviderRef,
        decode: *const f64,
        should_interpolate: bool,
        intent: i32,
    ) -> CgImageRef;
    fn CGImageRelease(image: CgImageRef);
}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {}

#[link(name = "objc")]
unsafe extern "C" {
    fn sel_registerName(name: *const c_char) -> ObjCSel;
    fn objc_msgSend();
}

/// RAII-владелец цветового пространства CoreGraphics.
struct ColorSpace(CgColorSpaceRef);

impl ColorSpace {
    fn device_rgb() -> Result<Self, RenderError> {
        // SAFETY: `CGColorSpaceCreateDeviceRGB` не требует аргументов и возвращает владеемый указатель.
        let raw = unsafe { CGColorSpaceCreateDeviceRGB() };
        if raw.is_null() {
            return Err(fail("CGColorSpaceCreateDeviceRGB failed"));
        }
        Ok(Self(raw))
    }
}

impl Drop for ColorSpace {
    fn drop(&mut self) {
        // SAFETY: `self.0` не нуль и освобождается ровно один раз.
        unsafe { CGColorSpaceRelease(self.0) };
    }
}

/// RAII-владелец `CFDataRef` с копией байтов кадра.
struct CfData(CfDataRef);

impl CfData {
    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let len = isize::try_from(bytes.len()).ok()?;
        // SAFETY: `bytes` валиден на время вызова; `CFDataCreate` копирует данные внутрь буфера CF.
        let raw = unsafe { CFDataCreate(ptr::null(), bytes.as_ptr(), len) };
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for CfData {
    fn drop(&mut self) {
        // SAFETY: `self.0` создан через `CFDataCreate` и ещё не освобождался.
        unsafe { CFRelease(self.0) };
    }
}

/// RAII-владелец `CGDataProviderRef`.
struct DataProvider(CgDataProviderRef);

impl DataProvider {
    fn from_cf_data(data: &CfData) -> Option<Self> {
        // SAFETY: `data.0` — валидный `CFDataRef`; провайдер удерживает на него собственную ссылку.
        let raw = unsafe { CGDataProviderCreateWithCFData(data.0) };
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for DataProvider {
    fn drop(&mut self) {
        // SAFETY: `self.0` не нуль и освобождается ровно один раз.
        unsafe { CGDataProviderRelease(self.0) };
    }
}

/// RAII-владелец `CGImageRef`.
struct CgImage(CgImageRef);

impl CgImage {
    fn create(
        size: (u32, u32),
        bytes_per_row: usize,
        space: &ColorSpace,
        provider: &DataProvider,
    ) -> Option<Self> {
        // SAFETY: все указатели не нулевые и остаются живы на протяжении вызова;
        // `CGImageCreate` удерживает `space` и `provider` самостоятельно.
        let raw = unsafe {
            CGImageCreate(
                size.0 as usize,
                size.1 as usize,
                8,
                32,
                bytes_per_row,
                space.0,
                BITMAP_INFO_BGRA32_PREMUL,
                provider.0,
                ptr::null(),
                false,
                CG_RENDERING_INTENT_DEFAULT,
            )
        };
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for CgImage {
    fn drop(&mut self) {
        // SAFETY: `self.0` не нуль и освобождается ровно один раз.
        unsafe { CGImageRelease(self.0) };
    }
}

/// Поверхность вывода CPU-кадра в `CALayer` окна macOS (`NSView`).
pub(crate) struct MacosPresenter<D, W> {
    ns_view: ObjCId,
    color_space: ColorSpace,
    pixels: Vec<u32>,
    bgra: Vec<u8>,
    size: (u32, u32),
    _window_owner: W,
    _display_owner: D,
}

impl<D: HasDisplayHandle, W: HasWindowHandle> MacosPresenter<D, W> {
    /// Создаёт CoreGraphics-презентер для `NSView` из `RawWindowHandle::AppKit`.
    pub(crate) fn new(display_owner: D, window_owner: W) -> Result<Self, RenderError> {
        let ns_view = extract_ns_view(&window_owner)?;
        let color_space = ColorSpace::device_rgb()?;
        enable_view_layer(ns_view);
        Ok(Self {
            ns_view,
            color_space,
            pixels: Vec::new(),
            bgra: Vec::new(),
            size: (0, 0),
            _window_owner: window_owner,
            _display_owner: display_owner,
        })
    }

    /// Рисует кадр в локальный буфер и обновляет `layer.contents` у `NSView`.
    pub(crate) fn draw(
        &mut self,
        size: (u32, u32),
        paint: &mut dyn FnMut(Canvas<'_>, usize),
    ) -> bool {
        if size.0 == 0 || size.1 == 0 {
            return true;
        }
        let Some(byte_len) = buffer_byte_len(size, super::MAX_FRAME_BYTES) else {
            return false;
        };
        let age = self.prepare_buffers(size, byte_len);
        let canvas = Canvas {
            pixels: &mut self.pixels,
            width: size.0 as usize,
            height: size.1 as usize,
            clip: 0..size.1 as usize,
        };
        paint(canvas, age);
        self.present_frame(size)
    }

    fn prepare_buffers(&mut self, size: (u32, u32), byte_len: usize) -> usize {
        let pixel_count = byte_len / 4;
        if self.size != size || self.pixels.len() != pixel_count {
            self.pixels.resize(pixel_count, 0);
            self.bgra.resize(byte_len, 0);
            self.size = size;
            return 0;
        }
        1
    }

    fn present_frame(&mut self, size: (u32, u32)) -> bool {
        let Some(bytes_per_row) = usize::try_from(size.0).ok().and_then(|w| w.checked_mul(4))
        else {
            return false;
        };
        convert_argb_to_bytes(&self.pixels, &mut self.bgra, PixelLayout::Bgra32, true);
        let Some(image) = build_image(&self.bgra, size, bytes_per_row, &self.color_space) else {
            return false;
        };
        attach_layer_contents(self.ns_view, image.0)
    }
}

fn build_image(
    bytes: &[u8],
    size: (u32, u32),
    bytes_per_row: usize,
    space: &ColorSpace,
) -> Option<CgImage> {
    let cf_data = CfData::from_bytes(bytes)?;
    let provider = DataProvider::from_cf_data(&cf_data)?;
    CgImage::create(size, bytes_per_row, space, &provider)
}

fn extract_ns_view<W: HasWindowHandle>(owner: &W) -> Result<ObjCId, RenderError> {
    let handle = owner.window_handle().map_err(fail)?;
    match handle.as_raw() {
        RawWindowHandle::AppKit(appkit) => Ok(appkit.ns_view.as_ptr()),
        _ => Err(fail("Ожидалось AppKit NSView для CPU-вывода на macOS")),
    }
}

fn enable_view_layer(ns_view: ObjCId) {
    // SAFETY: `ns_view` — валидный `NSView`; селектор `setWantsLayer:` принимает `bool`.
    unsafe {
        let sel = sel_registerName(c"setWantsLayer:".as_ptr());
        let send: unsafe extern "C" fn(ObjCId, ObjCSel, bool) =
            std::mem::transmute(objc_msgSend as *const ());
        send(ns_view, sel, true);
    }
}

fn attach_layer_contents(ns_view: ObjCId, image: CgImageRef) -> bool {
    // SAFETY: `ns_view` — валидный `NSView`; `CALayer::setContents:` удерживает переданный `CGImageRef`.
    unsafe {
        let layer_sel = sel_registerName(c"layer".as_ptr());
        let get_layer: unsafe extern "C" fn(ObjCId, ObjCSel) -> ObjCId =
            std::mem::transmute(objc_msgSend as *const ());
        let layer = get_layer(ns_view, layer_sel);
        if layer.is_null() {
            return false;
        }
        let set_sel = sel_registerName(c"setContents:".as_ptr());
        let set_contents: unsafe extern "C" fn(ObjCId, ObjCSel, CgImageRef) =
            std::mem::transmute(objc_msgSend as *const ());
        set_contents(layer, set_sel, image);
        true
    }
}

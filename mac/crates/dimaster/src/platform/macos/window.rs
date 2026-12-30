//! Нативная обёртка над `NSWindow` и `NSView` для macOS (AppKit).
//!
//! Обеспечивает `wantsLayer = true` на корневом `NSView`, чтобы с одним и тем же
//! окном работали и CPU-рендер (`CGContext`/`CALayer`), и Metal-поверхность `wgpu`.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSCursor, NSRequestUserAttentionType, NSView,
    NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView,
    NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use raw_window_handle::{
    AppKitDisplayHandle, AppKitWindowHandle, RawDisplayHandle, RawWindowHandle,
};

use super::events::{logical_to_physical_size, sanitize_scale_factor};
use crate::platform::types::{
    CursorIcon, Fullscreen, PhysicalPosition, PhysicalSize, ResizeDirection, UserAttentionType,
};

/// Конфигурация создаваемого окна macOS.
pub(crate) struct MacosWindowSpec<'a> {
    /// Заголовок окна.
    pub(crate) title: &'a str,
    /// Начальная ширина в логических точках (pt).
    pub(crate) width: f64,
    /// Начальная высота в логических точках (pt).
    pub(crate) height: f64,
    /// Показывать ли системную строку заголовка.
    pub(crate) decorations: bool,
    /// Включить ли прозрачный фон окна.
    pub(crate) transparent: bool,
    /// Включить ли системное размытие (`NSVisualEffectView`).
    pub(crate) blur: bool,
    /// Показывать ли окно сразу.
    pub(crate) visible: bool,
}

/// Нативное окно AppKit с корневым `NSView` и опциональным слоем размытия.
pub(crate) struct MacosWindow {
    window: Retained<NSWindow>,
    view: Retained<NSView>,
    effect_view: Option<Retained<NSVisualEffectView>>,
    cursor_visible: bool,
}

// SAFETY: `NSWindow`/`NSView` используются только из главного потока;
// доступ из `Window` сериализуется через `Mutex` и `MainThreadMarker`.
unsafe impl Send for MacosWindow {}
unsafe impl Sync for MacosWindow {}

impl MacosWindow {
    /// Создаёт `NSWindow` и `NSView` с включённым `CALayer`.
    pub(crate) fn new(mtm: MainThreadMarker, spec: MacosWindowSpec<'_>) -> Result<Self, String> {
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(spec.width, spec.height));
        let style = style_mask(spec.decorations);
        let window = create_ns_window(mtm, frame, style);
        let view = NSView::initWithFrame(NSView::alloc(mtm), frame);
        view.setWantsLayer(true);

        let effect_view = configure_window_appearance(&window, &view, mtm, &spec);
        window.setTitle(&NSString::from_str(spec.title));
        window.center();
        if spec.visible {
            window.makeKeyAndOrderFront(None);
        }

        Ok(Self {
            window,
            view,
            effect_view,
            cursor_visible: true,
        })
    }

    /// Возвращает `RawDisplayHandle::AppKit` для `raw-window-handle`.
    pub(crate) fn raw_display_handle(&self) -> RawDisplayHandle {
        RawDisplayHandle::AppKit(AppKitDisplayHandle::new())
    }

    /// Возвращает `RawWindowHandle::AppKit`, указывающий на корневой `NSView`.
    pub(crate) fn raw_window_handle(&self) -> Result<RawWindowHandle, String> {
        let ptr = Retained::as_ptr(&self.view) as *mut c_void;
        let ns_view =
            NonNull::new(ptr).ok_or_else(|| "AppKit вернул пустой указатель NSView".to_owned())?;
        Ok(RawWindowHandle::AppKit(AppKitWindowHandle::new(ns_view)))
    }

    /// Возвращает текущий коэффициент масштабирования Retina (`backingScaleFactor`).
    pub(crate) fn scale_factor(&self) -> f64 {
        sanitize_scale_factor(self.window.backingScaleFactor())
    }

    /// Возвращает физический размер клиентской области в пикселях.
    pub(crate) fn inner_size(&self) -> PhysicalSize<u32> {
        let bounds = self.view.bounds();
        logical_to_physical_size(bounds.size.width, bounds.size.height, self.scale_factor())
    }

    /// Обновляет заголовок окна.
    pub(crate) fn set_title(&self, title: &str) {
        self.window.setTitle(&NSString::from_str(title));
    }

    /// Показывает или скрывает окно.
    pub(crate) fn set_visible(&self, visible: bool) {
        if visible {
            self.window.makeKeyAndOrderFront(None);
        } else {
            self.window.orderOut(None);
        }
    }

    /// Переключает системные декорации (рамку и кнопки окна).
    pub(crate) fn set_decorations(&self, decorations: bool) {
        self.window.setStyleMask(style_mask(decorations));
    }

    /// Включает или выключает системное размытие (`NSVisualEffectView`).
    pub(crate) fn set_blur(&mut self, blur: bool) {
        if let Some(effect) = &self.effect_view {
            effect.setHidden(!blur);
        }
    }

    /// Сворачивает или восстанавливает окно из Dock.
    pub(crate) fn set_minimized(&self, minimized: bool) {
        if minimized {
            self.window.miniaturize(None);
        } else {
            self.window.deminiaturize(None);
        }
    }

    /// Проверяет, развёрнуто ли окно (`isZoomed`).
    pub(crate) fn is_maximized(&self) -> bool {
        self.window.isZoomed()
    }

    /// Переключает состояние zoom окна при расхождении с `maximized`.
    pub(crate) fn set_maximized(&self, maximized: bool) {
        if self.window.isZoomed() != maximized {
            self.window.zoom(None);
        }
    }

    /// Возвращает `Fullscreen::Borderless(None)`, если окно в полноэкранном режиме.
    pub(crate) fn fullscreen(&self) -> Option<Fullscreen> {
        let mask = self.window.styleMask();
        if mask.contains(NSWindowStyleMask::FullScreen) {
            Some(Fullscreen::Borderless(None))
        } else {
            None
        }
    }

    /// Включает или выключает нативный полноэкранный режим macOS.
    pub(crate) fn set_fullscreen(&self, fs: Option<Fullscreen>) {
        if self.fullscreen().is_some() != fs.is_some() {
            self.window.toggleFullScreen(None);
        }
    }

    /// Помечает `NSView` как требующий перерисовки.
    pub(crate) fn request_redraw(&self) {
        self.view.setNeedsDisplay(true);
    }

    /// Запрашивает новый физический размер клиентской области.
    pub(crate) fn request_inner_size(&self, size: PhysicalSize<u32>) -> Option<PhysicalSize<u32>> {
        let scale = self.scale_factor();
        let logical = NSSize::new(size.width as f64 / scale, size.height as f64 / scale);
        self.window.setContentSize(logical);
        Some(self.inner_size())
    }

    /// Меняет форму указателя мыши через `NSCursor`.
    pub(crate) fn set_cursor(&self, icon: CursorIcon) {
        let cursor = map_cursor(icon);
        cursor.set();
    }

    /// Показывает или скрывает курсор мыши, избегая дисбаланса счётчика AppKit.
    pub(crate) fn set_cursor_visible(&mut self, visible: bool) {
        if self.cursor_visible == visible {
            return;
        }
        self.cursor_visible = visible;
        if visible {
            NSCursor::unhide();
        } else {
            NSCursor::hide();
        }
    }

    /// Подпрыгивание иконки в Dock при запросе внимания пользователя.
    pub(crate) fn request_user_attention(&self, kind: Option<UserAttentionType>) {
        let Some(_) = kind else { return };
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            app.requestUserAttention(NSRequestUserAttentionType::InformationalRequest);
        }
    }

    /// На macOS системная строка заголовка сама обрабатывает перетаскивание окна.
    pub(crate) fn drag_window(&self) -> Result<(), ()> {
        Ok(())
    }

    /// Изменение размера мышью обрабатывается самой системой macOS.
    pub(crate) fn drag_resize_window(&self, _dir: ResizeDirection) -> Result<(), ()> {
        Ok(())
    }

    /// Управление IME (зарезервировано для `NSTextInputClient`).
    pub(crate) fn set_ime_allowed(&self, _allowed: bool) {}

    /// Позиция окна кандидатов IME (зарезервировано для `NSTextInputClient`).
    pub(crate) fn set_ime_cursor_area(
        &self,
        _position: PhysicalPosition<u32>,
        _size: PhysicalSize<u32>,
    ) {
    }
}

fn style_mask(decorations: bool) -> NSWindowStyleMask {
    if decorations {
        NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
    } else {
        NSWindowStyleMask::Borderless | NSWindowStyleMask::Resizable
    }
}

fn create_ns_window(
    mtm: MainThreadMarker,
    frame: NSRect,
    style: NSWindowStyleMask,
) -> Retained<NSWindow> {
    // SAFETY: стандартная инициализация `NSWindow` в главном потоке.
    unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            frame,
            style,
            NSBackingStoreType::Buffered,
            false,
        )
    }
}

fn configure_window_appearance(
    window: &NSWindow,
    view: &NSView,
    mtm: MainThreadMarker,
    spec: &MacosWindowSpec<'_>,
) -> Option<Retained<NSVisualEffectView>> {
    if spec.transparent || spec.blur {
        window.setOpaque(false);
    }
    if !spec.blur {
        window.setContentView(Some(view));
        return None;
    }
    let effect = create_effect_view(mtm, view.bounds());
    effect.addSubview(view);
    window.setContentView(Some(&effect));
    Some(effect)
}

fn create_effect_view(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSVisualEffectView> {
    let effect = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), frame);
    effect.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);
    effect.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    effect.setState(NSVisualEffectState::Active);
    effect
}

fn map_cursor(icon: CursorIcon) -> Retained<NSCursor> {
    // resizeUpDownCursor/resizeLeftRightCursor нужны для совместимости с macOS 11–14
    // (rowResizeCursorInDirections появился только в macOS 15).
    #[allow(deprecated)]
    match icon {
        CursorIcon::Text => NSCursor::IBeamCursor(),
        CursorIcon::Pointer => NSCursor::pointingHandCursor(),
        CursorIcon::NResize | CursorIcon::SResize => NSCursor::resizeUpDownCursor(),
        CursorIcon::EResize | CursorIcon::WResize => NSCursor::resizeLeftRightCursor(),
        _ => NSCursor::arrowCursor(),
    }
}

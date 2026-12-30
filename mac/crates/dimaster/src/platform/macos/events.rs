#![forbid(unsafe_code)]
#![allow(dead_code)]
//! Чистая трансляция сырых оконных и мышиных событий macOS в `platform::types::WindowEvent`.
//!
//! Не содержит `unsafe` и не зависит от AppKit, благодаря чему логика
//! конвертации координат (включая переворот оси Y и масштаб Retina)
//! полностью тестируется на Linux.

use crate::platform::types::{
    ElementState, MouseButton, MouseScrollDelta, PhysicalPosition, PhysicalSize, WindowEvent,
};

/// Нормализует коэффициент масштабирования, защищая от нулевых и `NaN`-значений.
pub(crate) fn sanitize_scale_factor(scale_factor: f64) -> f64 {
    if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    }
}

/// Переводит логический размер в точках AppKit (pt) в физические пиксели.
pub(crate) fn logical_to_physical_size(
    width_pt: f64,
    height_pt: f64,
    scale_factor: f64,
) -> PhysicalSize<u32> {
    let scale = sanitize_scale_factor(scale_factor);
    let width = (width_pt.max(0.0) * scale).round() as u32;
    let height = (height_pt.max(0.0) * scale).round() as u32;
    PhysicalSize::new(width, height)
}

/// Переводит координаты курсора из системы AppKit (начало снизу слева) в верхне-левую.
pub(crate) fn cursor_to_physical_position(
    x_pt: f64,
    y_pt: f64,
    view_height_pt: f64,
    scale_factor: f64,
) -> PhysicalPosition<f64> {
    let scale = sanitize_scale_factor(scale_factor);
    let flipped_y = (view_height_pt - y_pt).max(0.0);
    PhysicalPosition::new(x_pt.max(0.0) * scale, flipped_y * scale)
}

/// Преобразует номер кнопки `NSEvent buttonNumber` в `MouseButton`.
pub(crate) fn translate_mouse_button(button_number: isize) -> MouseButton {
    match button_number {
        0 => MouseButton::Left,
        1 => MouseButton::Right,
        2 => MouseButton::Middle,
        3 => MouseButton::Back,
        4 => MouseButton::Forward,
        other => MouseButton::Other(other.clamp(0, u16::MAX as isize) as u16),
    }
}

/// Преобразует дельту колеса мыши/трекпада macOS в `MouseScrollDelta`.
///
/// Для трекпадов (`has_precise_deltas = true`) координаты масштабируются в физические
/// пиксели; для дискретного колеса передаётся строчная дельта.
pub(crate) fn translate_scroll_delta(
    delta_x: f64,
    delta_y: f64,
    has_precise_deltas: bool,
    scale_factor: f64,
) -> MouseScrollDelta {
    if has_precise_deltas {
        let scale = sanitize_scale_factor(scale_factor);
        MouseScrollDelta::PixelDelta(PhysicalPosition::new(delta_x * scale, delta_y * scale))
    } else {
        MouseScrollDelta::LineDelta(delta_x as f32, delta_y as f32)
    }
}

/// Формирует событие изменения размера окна из логических размеров `NSView`.
pub(crate) fn resize_event(width_pt: f64, height_pt: f64, scale_factor: f64) -> WindowEvent {
    WindowEvent::Resized(logical_to_physical_size(width_pt, height_pt, scale_factor))
}

/// Формирует событие перемещения курсора.
pub(crate) fn cursor_moved_event(
    x_pt: f64,
    y_pt: f64,
    view_height_pt: f64,
    scale_factor: f64,
) -> WindowEvent {
    WindowEvent::CursorMoved {
        position: cursor_to_physical_position(x_pt, y_pt, view_height_pt, scale_factor),
    }
}

/// Формирует событие нажатия или отпускания кнопки мыши.
pub(crate) fn mouse_input_event(pressed: bool, button_number: isize) -> WindowEvent {
    WindowEvent::MouseInput {
        state: if pressed {
            ElementState::Pressed
        } else {
            ElementState::Released
        },
        button: translate_mouse_button(button_number),
    }
}

/// Формирует событие фокуса окна.
pub(crate) const fn focus_event(focused: bool) -> WindowEvent {
    WindowEvent::Focused(focused)
}

/// Формирует событие запроса закрытия окна.
pub(crate) const fn close_requested_event() -> WindowEvent {
    WindowEvent::CloseRequested
}

/// Формирует событие смены масштаба Retina (`backingScaleFactor`).
pub(crate) fn scale_factor_changed_event(scale_factor: f64) -> WindowEvent {
    WindowEvent::ScaleFactorChanged {
        scale_factor: sanitize_scale_factor(scale_factor),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_logical_resize_by_scale_factor() {
        let size = logical_to_physical_size(800.0, 600.0, 2.0);
        assert_eq!(size, PhysicalSize::new(1600, 1200));

        let fallback = logical_to_physical_size(800.0, 600.0, 0.0);
        assert_eq!(fallback, PhysicalSize::new(800, 600));
    }

    #[test]
    fn flips_appkit_y_axis_for_cursor() {
        let pos = cursor_to_physical_position(100.0, 50.0, 400.0, 2.0);
        assert_eq!(pos, PhysicalPosition::new(200.0, 700.0));

        let clamped = cursor_to_physical_position(-10.0, 450.0, 400.0, 2.0);
        assert_eq!(clamped, PhysicalPosition::new(0.0, 0.0));
    }

    #[test]
    fn maps_mouse_buttons() {
        assert_eq!(translate_mouse_button(0), MouseButton::Left);
        assert_eq!(translate_mouse_button(1), MouseButton::Right);
        assert_eq!(translate_mouse_button(2), MouseButton::Middle);
        assert_eq!(translate_mouse_button(3), MouseButton::Back);
        assert_eq!(translate_mouse_button(4), MouseButton::Forward);
        assert_eq!(translate_mouse_button(7), MouseButton::Other(7));
    }

    #[test]
    fn maps_precise_and_line_scroll_deltas() {
        match translate_scroll_delta(1.5, -2.0, true, 2.0) {
            MouseScrollDelta::PixelDelta(pos) => assert_eq!(pos, PhysicalPosition::new(3.0, -4.0)),
            other => panic!("unexpected delta: {other:?}"),
        }
        match translate_scroll_delta(0.0, -3.0, false, 2.0) {
            MouseScrollDelta::LineDelta(dx, dy) => {
                assert_eq!(dx, 0.0);
                assert_eq!(dy, -3.0);
            }
            other => panic!("unexpected delta: {other:?}"),
        }
    }

    #[test]
    fn builds_focus_close_and_scale_events() {
        assert!(matches!(focus_event(true), WindowEvent::Focused(true)));
        assert!(matches!(
            close_requested_event(),
            WindowEvent::CloseRequested
        ));
        assert!(matches!(
            scale_factor_changed_event(f64::NAN),
            WindowEvent::ScaleFactorChanged { scale_factor } if (scale_factor - 1.0).abs() < f64::EPSILON
        ));
        assert!(matches!(
            mouse_input_event(true, 0),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
            }
        ));
    }
}

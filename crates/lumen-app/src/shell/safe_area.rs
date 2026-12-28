//! The safe area: the part of a phone's screen that the status bar, the Dynamic Island, a camera cutout and the
//! system bars leave free. The egui screens are laid out inside it.
//!
//! * iOS: winit's inner size and position are the safe area's, read for each frame. egui-winit reads it only on
//!   the resize events it is given, and during a Stream it gets none, so a turned phone kept the old one.
//!   An iPad window's controls (`window_controls`) lie over it and widen it.
//! * Android: winit 0.30 hands over the activity's content rectangle, which this module turns into insets.
//!   GameActivity draws edge to edge, so that rectangle is the whole window and the status bar lies over it:
//!   the system bars' and a cutout's insets come from GameActivity itself and widen them.
//! * Desktop: no insets.

use egui::SafeAreaInsets;
use egui::epaint::MarginF32;

/// Insets, in egui points, from the window size and the visible content rectangle (`left`, `top`, `right`,
/// `bottom`), both in physical pixels, at `scale` pixels per point. None when the rectangle is empty (not
/// known yet). Only phones report a content rectangle; the tests use it everywhere.
#[cfg_attr(
    not(any(target_os = "android", target_os = "ios", test)),
    allow(dead_code)
)]
pub fn from_content_rect(
    window: (u32, u32),
    rect: (i32, i32, i32, i32),
    scale: f64,
) -> Option<SafeAreaInsets> {
    let (left, top, right, bottom) = rect;
    if right <= left || bottom <= top || scale <= 0.0 {
        return None;
    }
    let to_points = |px: i64| (px.max(0) as f64 / scale) as f32;
    Some(SafeAreaInsets(MarginF32 {
        left: to_points(i64::from(left)),
        top: to_points(i64::from(top)),
        right: to_points(i64::from(window.0) - i64::from(right)),
        bottom: to_points(i64::from(window.1) - i64::from(bottom)),
    }))
}

/// `insets` widened so each side also covers `bars` (`left`, `top`, `right`, `bottom`, in physical pixels at
/// `scale` pixels per point): the system bars and a camera cutout, which lie over the window when it is drawn
/// edge to edge, as GameActivity's is (its content rectangle is then the whole window).
#[cfg_attr(not(any(target_os = "android", target_os = "ios", test)), allow(dead_code))]
pub fn with_bars(
    insets: Option<SafeAreaInsets>,
    bars: (i32, i32, i32, i32),
    scale: f64,
) -> Option<SafeAreaInsets> {
    if scale <= 0.0 {
        return insets;
    }
    let to_points = |px: i32| (f64::from(px.max(0)) / scale) as f32;
    let (left, top, right, bottom) = bars;
    let mut m = insets.map_or(MarginF32::ZERO, |i| i.0);
    m.left = m.left.max(to_points(left));
    m.top = m.top.max(to_points(top));
    m.right = m.right.max(to_points(right));
    m.bottom = m.bottom.max(to_points(bottom));
    Some(SafeAreaInsets(m))
}

/// The insets this platform reports for the window, when egui-winit does not fill them in itself.
pub fn platform_insets(window: &winit::window::Window) -> Option<SafeAreaInsets> {
    #[cfg(target_os = "android")]
    {
        use winit::platform::android::WindowExtAndroid;
        let size = window.inner_size();
        let r = window.content_rect();
        let insets = from_content_rect(
            (size.width, size.height),
            (r.left, r.top, r.right, r.bottom),
            window.scale_factor(),
        );
        match super::game_activity::safe_insets() {
            Some(bars) => with_bars(insets, bars, window.scale_factor()),
            None => insets,
        }
    }
    #[cfg(target_os = "ios")]
    {
        let (screen, safe) = (window.outer_size(), window.inner_size());
        let from = window.outer_position().ok()?;
        let at = window.inner_position().ok()?;
        let (left, top) = (at.x - from.x, at.y - from.y);
        let insets = from_content_rect(
            (screen.width, screen.height),
            (
                left,
                top,
                left + safe.width as i32,
                top + safe.height as i32,
            ),
            window.scale_factor(),
        );
        match super::window_controls::insets(window) {
            Some(bars) => with_bars(insets, bars, window.scale_factor()),
            None => insets,
        }
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let _ = window;
        None
    }
}

/// Runs `add` in a child of `ui` that covers only the safe area.
pub fn inside<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let rect = ui.ctx().content_rect();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), add)
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_rect_becomes_insets_in_points() {
        // A 1080x2400 phone at 2.75: a 132 px status bar and a 132 px navigation bar.
        let i = from_content_rect((1080, 2400), (0, 132, 1080, 2268), 2.75).unwrap();
        assert_eq!(i.0.top, 48.0);
        assert_eq!(i.0.bottom, 48.0);
        assert_eq!(i.0.left, 0.0);
        assert_eq!(i.0.right, 0.0);
    }

    #[test]
    fn cutout_on_the_side_in_landscape() {
        let i = from_content_rect((2400, 1080), (110, 0, 2400, 1080), 2.0).unwrap();
        assert_eq!(i.0.left, 55.0);
        assert_eq!(i.0.right, 0.0);
    }

    #[test]
    fn bars_over_an_edge_to_edge_window() {
        // GameActivity's window covers the whole 1080x2400 screen at 2.625 (the API 34 emulator), so its
        // content rectangle gives no insets; the 128 px status bar and 126 px navigation bar must.
        let full = from_content_rect((1080, 2400), (0, 0, 1080, 2400), 2.625);
        let i = with_bars(full, (0, 128, 0, 126), 2.625).unwrap();
        assert!((i.0.top - 128.0 / 2.625).abs() < 1e-4);
        assert!((i.0.bottom - 48.0).abs() < 1e-4);
        assert_eq!(i.0.left, 0.0);
        assert_eq!(i.0.right, 0.0);
        // So with no soft keyboard on the screen, the Keyboard toolbar ends above the navigation bar.
        let screen = 2400.0 / 2.625;
        let bottom = crate::soft_keyboard::toolbar_bottom(screen, screen - i.0.bottom, 0.0);
        assert!((bottom * 2.625 - (2400.0 - 126.0)).abs() < 0.01);
    }

    #[test]
    fn bars_and_content_rect_take_the_larger_side() {
        // The content rectangle already leaves a 55 point cutout on the left; the bars add the top.
        let content = from_content_rect((2400, 1080), (110, 0, 2400, 1080), 2.0);
        let i = with_bars(content, (0, 60, 20, 0), 2.0).unwrap();
        assert_eq!(i.0.left, 55.0);
        assert_eq!(i.0.top, 30.0);
        assert_eq!(i.0.right, 10.0);
        assert_eq!(i.0.bottom, 0.0);
        // No content rectangle yet: the bars alone; negative values count as none.
        let i = with_bars(None, (-5, 64, 0, 0), 2.0).unwrap();
        assert_eq!(i.0.left, 0.0);
        assert_eq!(i.0.top, 32.0);
    }

    #[test]
    fn empty_rect_is_unknown() {
        assert!(from_content_rect((1080, 2400), (0, 0, 0, 0), 2.0).is_none());
        // A rectangle bigger than the window gives no negative insets.
        let i = from_content_rect((100, 100), (0, 0, 120, 120), 1.0).unwrap();
        assert_eq!(i.0.right, 0.0);
        assert_eq!(i.0.bottom, 0.0);
    }
}
